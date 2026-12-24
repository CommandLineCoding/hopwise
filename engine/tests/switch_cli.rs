//! The switch command line.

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

fn wire(net: &mut Network, link: u32, a: (u32, &str), b: (u32, &str)) {
    cmd(
        net,
        json!({
            "cmd": "connect", "link": link, "cable": "auto",
            "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}
        }),
    );
}

fn cli(net: &mut Network, device: u32, line: &str) -> String {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": line}),
    );
    net.run_until_idle()
        .terminal
        .iter()
        .filter(|t| t.device == device)
        .map(|t| t.text.clone())
        .collect()
}

fn prompt(net: &mut Network, device: u32) -> String {
    cmd(net, json!({"cmd": "prompt", "device": device}))["prompt"]
        .as_str()
        .unwrap()
        .to_string()
}

fn ping(net: &mut Network, from: u32, to: &str) -> String {
    cli(net, from, &format!("ping -c 2 {to}"))
}

/// PC0 (1) and PC1 (2) on Switch0 (3), ports fa0/1 and fa0/2.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 3, "switch", "Switch0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (2, "eth0"), (3, "fa0/2"));
    for (id, ip) in [(1, "192.168.1.10"), (2, "192.168.1.11")] {
        cmd(
            &mut net,
            json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}),
        );
    }
    net
}

#[test]
fn the_prompt_follows_the_mode() {
    let mut net = lab();
    assert_eq!(prompt(&mut net, 3), "Switch0> ");
    cli(&mut net, 3, "enable");
    assert_eq!(prompt(&mut net, 3), "Switch0# ");
    cli(&mut net, 3, "configure terminal");
    assert_eq!(prompt(&mut net, 3), "Switch0(config)# ");
    cli(&mut net, 3, "interface fa0/3");
    assert_eq!(prompt(&mut net, 3), "Switch0(config-if)# ");
    cli(&mut net, 3, "end");
    assert_eq!(prompt(&mut net, 3), "Switch0# ");
    cli(&mut net, 3, "disable");
    assert_eq!(prompt(&mut net, 3), "Switch0> ");
}

#[test]
fn words_can_be_shortened() {
    let mut net = lab();
    cli(&mut net, 3, "en");
    let out = cli(&mut net, 3, "conf t");
    assert!(out.contains("Enter configuration commands"), "{out}");
    assert_eq!(prompt(&mut net, 3), "Switch0(config)# ");
    cli(&mut net, 3, "int fa0/1");
    assert_eq!(prompt(&mut net, 3), "Switch0(config-if)# ");
}

#[test]
fn the_mac_table_lists_what_the_switch_learned() {
    let mut net = lab();
    ping(&mut net, 1, "192.168.1.11");
    let out = cli(&mut net, 3, "show mac address-table");
    assert!(out.contains("Mac Address Table"), "{out}");
    assert!(out.contains("0001.4a00.0001"), "{out}");
    assert!(out.contains("0001.4a00.0002"), "{out}");
    assert!(out.contains("DYNAMIC"), "{out}");
    assert!(out.contains("Fa0/1") && out.contains("Fa0/2"), "{out}");
    assert!(
        out.contains("Total Mac Addresses for this criterion: 2"),
        "{out}"
    );
}

#[test]
fn the_mac_table_can_be_cleared() {
    let mut net = lab();
    ping(&mut net, 1, "192.168.1.11");
    cli(&mut net, 3, "enable");
    cli(&mut net, 3, "clear mac address-table dynamic");
    let out = cli(&mut net, 3, "show mac address-table");
    assert!(
        out.contains("Total Mac Addresses for this criterion: 0"),
        "{out}"
    );
}

#[test]
fn interface_status_shows_cables() {
    let mut net = lab();
    let out = cli(&mut net, 3, "show interfaces status");
    let line = |port: &str| {
        out.lines()
            .find(|l| l.starts_with(port))
            .unwrap_or("")
            .to_string()
    };
    assert!(
        line("Fa0/1").contains("connected") && line("Fa0/1").contains("100"),
        "{out}"
    );
    assert!(
        line("Fa0/3").contains("notconnect") && line("Fa0/3").contains("auto"),
        "{out}"
    );
    assert!(out.contains("Gi0/2"), "{out}");
}

#[test]
fn a_port_that_is_shut_down_loses_its_link() {
    let mut net = lab();
    assert!(ping(&mut net, 1, "192.168.1.11").contains("2 received"));
    for l in ["enable", "configure terminal", "interface fa0/2"] {
        cli(&mut net, 3, l);
    }
    let out = cli(&mut net, 3, "shutdown");
    assert!(
        out.contains(
            "%LINK-5-CHANGED: Interface FastEthernet0/2, changed state to administratively down"
        ),
        "{out}"
    );
    cli(&mut net, 3, "end");
    let status = cli(&mut net, 3, "show interfaces status");
    assert!(
        status
            .lines()
            .any(|l| l.starts_with("Fa0/2") && l.contains("disabled")),
        "{status}"
    );
    let out = ping(&mut net, 1, "192.168.1.11");
    assert!(out.contains("0 received"), "{out}");
    // The PC at the other end sees the link go down too.
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 2}));
    assert_eq!(snap["snapshot"]["link_up"], json!(false));
}

#[test]
fn a_shut_port_comes_back_with_no_shutdown() {
    let mut net = lab();
    for l in [
        "enable",
        "conf t",
        "interface fa0/2",
        "shutdown",
        "no shutdown",
        "end",
    ] {
        cli(&mut net, 3, l);
    }
    let out = ping(&mut net, 1, "192.168.1.11");
    assert!(out.contains("2 received"), "{out}");
}

#[test]
fn the_running_config_lists_the_name_and_shut_ports() {
    let mut net = lab();
    for l in [
        "enable",
        "conf t",
        "hostname Core",
        "interface g0/1",
        "shutdown",
        "end",
    ] {
        cli(&mut net, 3, l);
    }
    assert_eq!(prompt(&mut net, 3), "Core# ");
    let out = cli(&mut net, 3, "show running-config");
    assert!(out.contains("hostname Core"), "{out}");
    assert!(
        out.contains("interface GigabitEthernet0/1\r\n shutdown"),
        "{out}"
    );
    assert!(
        !out.contains("FastEthernet0/1"),
        "ports with no settings are left out: {out}"
    );
}

#[test]
fn the_name_changes_in_the_snapshot_and_a_config_event_is_sent() {
    let mut net = lab();
    cli(&mut net, 3, "enable");
    cli(&mut net, 3, "conf t");
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 3, "line": "hostname Core"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    assert!(
        events
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "config_changed"),
        "{events}"
    );
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 3}));
    assert_eq!(snap["snapshot"]["name"], json!("Core"));
}

#[test]
fn mistakes_get_the_usual_messages() {
    let mut net = lab();
    assert!(cli(&mut net, 3, "frobnicate").contains("% Invalid input detected at '^' marker."));
    assert!(cli(&mut net, 3, "show mac").contains("% Incomplete command."));
    assert!(
        cli(&mut net, 3, "configure terminal").contains("% Invalid input detected at '^' marker."),
        "not in user mode"
    );
    cli(&mut net, 3, "enable");
    cli(&mut net, 3, "conf t");
    assert!(cli(&mut net, 3, "interface fa0/99").contains("% Invalid interface"));
    assert!(
        cli(&mut net, 3, "shutdown").contains("% Invalid input detected at '^' marker."),
        "not in an interface"
    );
}

#[test]
fn question_mark_lists_the_next_words() {
    let mut net = lab();
    let out = cli(&mut net, 3, "show ?");
    assert!(out.contains("interfaces") && out.contains("mac"), "{out}");
    let out = cli(&mut net, 3, "show mac ?");
    assert!(out.contains("address-table"), "{out}");
    let out = cli(&mut net, 3, "?");
    assert!(out.contains("enable") && out.contains("show"), "{out}");
}

#[test]
fn do_runs_a_privileged_command_from_configuration() {
    let mut net = lab();
    cli(&mut net, 3, "enable");
    cli(&mut net, 3, "conf t");
    let out = cli(&mut net, 3, "do show running-config");
    assert!(out.contains("hostname Switch0"), "{out}");
    assert_eq!(prompt(&mut net, 3), "Switch0(config)# ");
}

#[test]
fn port_names_can_be_long_or_short() {
    let mut net = lab();
    cli(&mut net, 3, "enable");
    cli(&mut net, 3, "conf t");
    for name in [
        "FastEthernet0/5",
        "fastethernet0/5",
        "f0/5",
        "fa0/5",
        "gigabitethernet0/1",
        "gi0/1",
        "g0/2",
    ] {
        let out = cli(&mut net, 3, &format!("interface {name}"));
        assert!(!out.contains("Invalid"), "{name}: {out}");
    }
}

#[test]
fn a_bridge_has_no_command_line() {
    let mut net = Network::new();
    add(&mut net, 5, "bridge", "Bridge0");
    let reply: Value = serde_json::from_str(
        &net.apply_json(&json!({"cmd": "terminal", "device": 5, "line": "enable"}).to_string()),
    )
    .unwrap();
    assert_eq!(reply["ok"], json!(false));
}

#[test]
fn the_set_port_command_matches_the_command_line() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_port", "device": 3, "port": "fa0/2", "up": false}),
    );
    let out = ping(&mut net, 1, "192.168.1.11");
    assert!(out.contains("0 received"), "{out}");
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 3}));
    let ports = snap["snapshot"]["ports"].as_array().unwrap();
    let fa2 = ports.iter().find(|p| p["port"] == "fa0/2").unwrap();
    assert_eq!(fa2["admin_up"], json!(false));
    let err: Value = serde_json::from_str(&net.apply_json(
        &json!({"cmd": "set_port", "device": 1, "port": "eth0", "up": false}).to_string(),
    ))
    .unwrap();
    assert_eq!(err["ok"], json!(false));
}

#[test]
fn a_word_that_is_not_a_command_gets_a_marker_under_it() {
    let mut net = Network::new();
    add(&mut net, 1, "switch", "Switch0");
    cli(&mut net, 1, "enable");
    let out = cli(&mut net, 1, "show mac adress-table");
    // The prompt is "Switch0# ", 9 characters, and "adress-table" starts 9 characters into the line.
    assert!(
        out.starts_with(&format!("{}^", " ".repeat(9 + 9))),
        "{out:?}"
    );
    assert!(
        out.contains("% Invalid input detected at '^' marker."),
        "{out:?}"
    );
}
