//! Router and switch commands from lab sheets that came after the first set: descriptions,
//! traceroute, routes out of a port, OSPF options, a switch address, DHCP and NAT on a router.

use hopwise_engine::Network;
use serde_json::{Value, json};

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply: Value = serde_json::from_str(&net.apply_json(&value.to_string())).unwrap();
    assert_eq!(reply["ok"], json!(true), "command failed: {reply}");
    reply
}

fn add(net: &mut Network, id: u32, kind: &str, name: &str) {
    cmd(
        net,
        json!({"cmd": "add_device", "id": id, "kind": kind, "name": name}),
    );
}

fn pc(net: &mut Network, id: u32, name: &str, ip: &str, gw: &str) {
    add(net, id, "pc", name);
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": gw, "dns": ""}),
    );
}

fn wire(net: &mut Network, link: u32, a: (u32, &str), b: (u32, &str)) {
    cmd(
        net,
        json!({
            "cmd": "connect", "link": link, "cable": "auto",
            "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}
        }),
    );
}

/// Types one line at a device and returns what the terminal printed.
fn cli(net: &mut Network, device: u32, line: &str) -> String {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": line}),
    );
    let update = net.run_for(30_000_000);
    update
        .terminal
        .iter()
        .filter(|t| t.device == device)
        .map(|t| t.text.clone())
        .collect()
}

fn lines(net: &mut Network, device: u32, script: &[&str]) -> String {
    script.iter().map(|l| cli(net, device, l)).collect()
}

fn snapshot(net: &mut Network, device: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
}

fn config_lines(net: &mut Network, device: u32) -> Vec<String> {
    serde_json::from_value(snapshot(net, device)["config_lines"].clone()).unwrap()
}

/// Opens a copy of the device in a new network the way a saved lab does: the lines go back in.
fn restore(kind: &str, saved: &[String]) -> (Network, String) {
    let mut net = Network::new();
    add(&mut net, 1, kind, "D1");
    cmd(
        &mut net,
        json!({"cmd": "set_config_lines", "device": 1, "lines": saved}),
    );
    let printed: String = net
        .run_for(1_000_000)
        .terminal
        .iter()
        .map(|t| t.text.clone())
        .collect();
    (net, printed)
}

// Descriptions

#[test]
fn a_router_interface_keeps_a_description_of_several_words() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(
        &mut net,
        1,
        &[
            "enable",
            "configure terminal",
            "interface g0/1",
            "description Link to R2 over the lab bench",
        ],
    );
    let run = lines(&mut net, 1, &["end", "show running-config"]);
    assert!(
        run.contains(
            "interface GigabitEthernet0/1\r\n description Link to R2 over the lab bench\r\n"
        ),
        "{run}"
    );
    let shown = cli(&mut net, 1, "show interfaces g0/1");
    assert!(
        shown.contains("Description: Link to R2 over the lab bench"),
        "{shown}"
    );

    lines(
        &mut net,
        1,
        &[
            "configure terminal",
            "interface g0/1",
            "no description",
            "end",
        ],
    );
    let run = cli(&mut net, 1, "show running-config");
    assert!(!run.contains("description"), "{run}");
}

#[test]
fn a_router_description_is_kept_with_the_lab_and_comes_back_silently() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(
        &mut net,
        1,
        &["en", "conf t", "int g0/0", "desc To the office LAN", "end"],
    );
    let saved = config_lines(&mut net, 1);
    assert_eq!(
        saved,
        vec!["interface g0/0", " description To the office LAN", "exit"]
    );

    let (mut copy, printed) = restore("router", &saved);
    assert_eq!(printed, "", "nothing is printed when a lab opens");
    assert_eq!(config_lines(&mut copy, 1), saved);
    // The prompt is where it was, in user mode.
    let prompt = cmd(&mut copy, json!({"cmd": "prompt", "device": 1}))["prompt"].clone();
    assert_eq!(prompt, json!("D1> "));
}

#[test]
fn kept_lines_cannot_leave_configuration_mode() {
    let saved: Vec<String> = ["end", "interface g0/0", "description never", "exit"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let (mut copy, _) = restore("router", &saved);
    assert!(config_lines(&mut copy, 1).is_empty());
}

#[test]
fn a_switch_port_keeps_a_description() {
    let mut net = Network::new();
    add(&mut net, 1, "switch", "S1");
    lines(
        &mut net,
        1,
        &[
            "enable",
            "configure terminal",
            "interface fa0/3",
            "description Printer in room 12",
            "end",
        ],
    );
    let run = cli(&mut net, 1, "show running-config");
    assert!(
        run.contains("interface FastEthernet0/3\r\n description Printer in room 12\r\n"),
        "{run}"
    );
    let table = cli(&mut net, 1, "show interfaces description");
    assert!(table.contains("Printer in room 12"), "{table}");

    let saved = config_lines(&mut net, 1);
    let (mut copy, printed) = restore("switch", &saved);
    assert_eq!(printed, "");
    assert_eq!(config_lines(&mut copy, 1), saved);
}

#[test]
fn a_description_set_on_a_range_goes_on_every_port() {
    let mut net = Network::new();
    add(&mut net, 1, "switch", "S1");
    lines(
        &mut net,
        1,
        &[
            "en",
            "conf t",
            "interface range fa0/1 - 2",
            "description Lab PCs",
            "end",
        ],
    );
    let table = cli(&mut net, 1, "show interfaces description");
    assert_eq!(table.matches("Lab PCs").count(), 2, "{table}");
}

#[test]
fn tab_and_help_know_description() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(&mut net, 1, &["en", "conf t", "int g0/0"]);
    let help = cli(&mut net, 1, "desc?");
    assert!(help.contains("description"), "{help}");
    let options = cmd(
        &mut net,
        json!({"cmd": "complete", "device": 1, "line": "des"}),
    )["options"]
        .clone();
    assert_eq!(options, json!(["description"]));
    let _ = pc;
    let _ = wire;
}

#[test]
fn kept_lines_replace_what_was_set_before() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(
        &mut net,
        1,
        &["en", "conf t", "int g0/0", "desc Old text", "end"],
    );
    // Undo to a lab with no lines: the description goes.
    cmd(
        &mut net,
        json!({"cmd": "set_config_lines", "device": 1, "lines": []}),
    );
    assert!(config_lines(&mut net, 1).is_empty());
}
