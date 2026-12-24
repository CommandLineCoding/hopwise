//! The router command line.

use hopwise_engine::Network;
use serde_json::{Value, json};

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply: Value = serde_json::from_str(&net.apply_json(&value.to_string())).unwrap();
    assert_eq!(reply["ok"], json!(true), "command failed: {reply}");
    reply
}

fn pc(net: &mut Network, id: u32, name: &str, ip: &str, gw: &str) {
    cmd(
        net,
        json!({"cmd": "add_device", "id": id, "kind": "pc", "name": name}),
    );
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
    let update = net.run_until_idle();
    update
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

fn lines(net: &mut Network, device: u32, script: &[&str]) {
    for l in script {
        cli(net, device, l);
    }
}

fn snapshot(net: &mut Network, device: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
}

/// PC0 (1) - R1 (3) - R2 (4) - PC1 (2). The routers have no settings yet.
fn bare() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.3.10", "192.168.3.1");
    for (id, name) in [(3, "R1"), (4, "R2")] {
        cmd(
            &mut net,
            json!({"cmd": "add_device", "id": id, "kind": "router", "name": name}),
        );
    }
    wire(&mut net, 1, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 2, (3, "g0/1"), (4, "g0/0"));
    wire(&mut net, 3, (4, "g0/1"), (2, "eth0"));
    net
}

fn configure_r1(net: &mut Network) {
    lines(
        net,
        3,
        &[
            "enable",
            "configure terminal",
            "interface g0/0",
            "ip address 192.168.1.1 255.255.255.0",
            "no shutdown",
            "exit",
            "interface g0/1",
            "ip address 10.0.0.1 255.255.255.252",
            "no shutdown",
            "end",
        ],
    );
}

fn configure_r2(net: &mut Network) {
    lines(
        net,
        4,
        &[
            "en",
            "conf t",
            "int g0/0",
            "ip add 10.0.0.2 255.255.255.252",
            "no shut",
            "int g0/1",
            "ip add 192.168.3.1 255.255.255.0",
            "no shut",
            "end",
        ],
    );
}

#[test]
fn the_prompt_follows_the_mode() {
    let mut net = bare();
    assert_eq!(prompt(&mut net, 3), "R1> ");
    cli(&mut net, 3, "enable");
    assert_eq!(prompt(&mut net, 3), "R1# ");
    cli(&mut net, 3, "configure terminal");
    assert_eq!(prompt(&mut net, 3), "R1(config)# ");
    cli(&mut net, 3, "interface g0/0");
    assert_eq!(prompt(&mut net, 3), "R1(config-if)# ");
    cli(&mut net, 3, "exit");
    assert_eq!(prompt(&mut net, 3), "R1(config)# ");
    cli(&mut net, 3, "router rip");
    assert_eq!(prompt(&mut net, 3), "R1(config-router)# ");
    cli(&mut net, 3, "end");
    assert_eq!(prompt(&mut net, 3), "R1# ");
    cli(&mut net, 3, "disable");
    assert_eq!(prompt(&mut net, 3), "R1> ");
}

#[test]
fn a_configuration_typed_with_abbreviations_makes_a_ping_work() {
    let mut net = bare();
    configure_r1(&mut net);
    configure_r2(&mut net);
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip route 192.168.3.0 255.255.255.0 10.0.0.2",
            "end",
        ],
    );
    lines(
        &mut net,
        4,
        &[
            "conf t",
            "ip route 192.168.1.0 255.255.255.0 10.0.0.1",
            "end",
        ],
    );
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.3.10"}),
    );
    let update = net.run_until_idle();
    let out: String = update
        .terminal
        .iter()
        .filter(|t| t.device == 1)
        .map(|t| t.text.clone())
        .collect();
    assert!(out.contains("1 received"), "got: {out}");
    assert!(out.contains("ttl=62"), "got: {out}");
}

#[test]
fn the_settings_are_in_the_snapshot_so_the_panel_can_follow() {
    let mut net = bare();
    configure_r1(&mut net);
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "hostname Edge",
            "ip route 192.168.3.0 255.255.255.0 10.0.0.2",
            "end",
        ],
    );
    let snap = snapshot(&mut net, 3);
    assert_eq!(snap["name"], "Edge");
    assert_eq!(snap["interfaces"][0]["ip"], "192.168.1.1");
    assert_eq!(snap["interfaces"][1]["prefix"], 30);
    assert_eq!(snap["static_routes"][0]["next_hop"], "10.0.0.2");
    assert_eq!(prompt(&mut net, 3), "Edge# ");
}

#[test]
fn a_command_that_changes_the_config_raises_an_event() {
    let mut net = bare();
    cli(&mut net, 3, "enable");
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 3, "line": "configure terminal"}),
    );
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 3, "line": "hostname X"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    assert!(
        events
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "config_changed" && e["device"] == 3),
        "{events}"
    );
}

#[test]
fn shutdown_takes_the_link_down_and_the_brief_table_says_so() {
    let mut net = bare();
    configure_r1(&mut net);
    lines(&mut net, 3, &["conf t", "int g0/1", "shutdown", "end"]);
    let out = cli(&mut net, 3, "show ip interface brief");
    assert!(out.contains("GigabitEthernet0/0"), "{out}");
    assert!(out.contains("administratively down"), "{out}");
    assert_eq!(snapshot(&mut net, 4)["interfaces"][0]["link_up"], false);
    lines(&mut net, 3, &["conf t", "int g0/1", "no shutdown", "end"]);
    assert_eq!(snapshot(&mut net, 4)["interfaces"][0]["link_up"], true);
}

#[test]
fn show_ip_route_lists_connected_static_and_rip_routes() {
    let mut net = bare();
    configure_r1(&mut net);
    configure_r2(&mut net);
    lines(
        &mut net,
        3,
        &["conf t", "ip route 172.16.0.0 255.255.0.0 10.0.0.2", "end"],
    );
    let out = cli(&mut net, 3, "sh ip ro");
    assert!(
        out.contains("C    192.168.1.0/24 is directly connected, GigabitEthernet0/0"),
        "{out}"
    );
    assert!(
        out.contains("S    172.16.0.0/16 [1/0] via 10.0.0.2"),
        "{out}"
    );
}

#[test]
fn rip_configured_from_the_command_line_learns_routes() {
    let mut net = bare();
    configure_r1(&mut net);
    configure_r2(&mut net);
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "router rip",
            "version 2",
            "no auto-summary",
            "network 192.168.1.0",
            "network 10.0.0.0",
            "end",
        ],
    );
    lines(
        &mut net,
        4,
        &[
            "conf t",
            "router rip",
            "network 10.0.0.0",
            "network 192.168.3.0",
            "end",
        ],
    );
    let out = cli(&mut net, 3, "show ip route");
    assert!(
        out.contains("R    192.168.3.0/24 [120/1] via 10.0.0.2"),
        "{out}"
    );
    let out = cli(&mut net, 3, "show ip protocols");
    assert!(out.contains("rip"), "{out}");
}

#[test]
fn ping_from_the_router_prints_marks_and_a_success_rate() {
    let mut net = bare();
    configure_r1(&mut net);
    let out = cli(&mut net, 3, "ping 192.168.1.10");
    assert!(out.contains("!!!!!"), "{out}");
    assert!(out.contains("Success rate is 100 percent (5/5)"), "{out}");
    // The prompt comes back once the ping is over, in the mode it was typed in.
    assert_eq!(prompt(&mut net, 3), "R1# ");
    let out = cli(&mut net, 3, "ping 192.168.1.77");
    assert!(out.contains("....."), "{out}");
    assert!(out.contains("Success rate is 0 percent (0/5)"), "{out}");
}

#[test]
fn a_router_pings_its_own_address_without_a_cable() {
    let mut net = bare();
    configure_r1(&mut net);
    let out = cli(&mut net, 3, "ping 10.0.0.1");
    assert!(out.contains("Success rate is 100 percent (5/5)"), "{out}");
}

#[test]
fn mistakes_get_the_usual_messages() {
    let mut net = bare();
    cli(&mut net, 3, "enable");
    assert!(cli(&mut net, 3, "frobnicate").contains("% Invalid input detected at '^' marker."));
    assert!(cli(&mut net, 3, "show ip").contains("% Incomplete command."));
    assert!(cli(&mut net, 3, "show ip bogus").contains("% Invalid input detected at '^' marker."));
    cli(&mut net, 3, "conf t");
    assert!(cli(&mut net, 3, "interface g9/9").contains("% Invalid interface"));
    cli(&mut net, 3, "int g0/0");
    assert!(
        cli(&mut net, 3, "ip address 10.0.0.1 255.0.255.0")
            .contains("% Invalid input detected at '^' marker.")
    );
    // Nothing was changed by the bad line.
    assert_eq!(snapshot(&mut net, 3)["interfaces"][0]["ip"], "");
}

#[test]
fn question_mark_lists_what_can_come_next() {
    let mut net = bare();
    let out = cli(&mut net, 3, "show ?");
    assert!(out.contains("ip"), "{out}");
    assert!(out.contains("arp"), "{out}");
    let out = cli(&mut net, 3, "show ip ?");
    assert!(out.contains("route") && out.contains("interface"), "{out}");
    let out = cli(&mut net, 3, "en?");
    assert!(out.contains("enable"), "{out}");
    let out = cli(&mut net, 3, "?");
    assert!(out.contains("enable") && out.contains("ping"), "{out}");
}

#[test]
fn commands_of_the_wrong_mode_are_refused() {
    let mut net = bare();
    assert!(
        cli(&mut net, 3, "configure terminal").contains("% Invalid input detected at '^' marker.")
    );
    assert!(
        cli(&mut net, 3, "show running-config").contains("% Invalid input detected at '^' marker.")
    );
    cli(&mut net, 3, "enable");
    assert!(cli(&mut net, 3, "hostname X").contains("% Invalid input detected at '^' marker."));
}

#[test]
fn running_config_shows_what_was_set_and_do_works_inside_config() {
    let mut net = bare();
    configure_r1(&mut net);
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip route 192.168.3.0 255.255.255.0 10.0.0.2",
            "router rip",
            "network 10.0.0.0",
        ],
    );
    let out = cli(&mut net, 3, "do show running-config");
    assert!(out.contains("hostname R1"), "{out}");
    assert!(
        out.contains(" ip address 192.168.1.1 255.255.255.0"),
        "{out}"
    );
    assert!(
        out.contains("ip route 192.168.3.0 255.255.255.0 10.0.0.2"),
        "{out}"
    );
    assert!(out.contains(" network 10.0.0.0"), "{out}");
    // The mode did not change.
    assert_eq!(prompt(&mut net, 3), "R1(config-router)# ");
}

#[test]
fn no_commands_undo_their_settings() {
    let mut net = bare();
    configure_r1(&mut net);
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip route 192.168.3.0 255.255.255.0 10.0.0.2",
            "no ip route 192.168.3.0 255.255.255.0 10.0.0.2",
            "int g0/1",
            "no ip address",
            "end",
        ],
    );
    let snap = snapshot(&mut net, 3);
    assert_eq!(snap["static_routes"].as_array().unwrap().len(), 0);
    assert_eq!(snap["interfaces"][1]["ip"], "");
}

#[test]
fn a_pc_still_has_its_own_shell() {
    let mut net = bare();
    assert_eq!(prompt(&mut net, 1), "pc0:~$ ");
}

#[test]
fn a_word_that_is_not_a_command_gets_a_marker_under_it() {
    let mut net = bare();
    lines(&mut net, 3, &["enable", "configure terminal"]);
    let out = cli(&mut net, 3, "intrface g0/0");
    // The prompt is "R1(config)# ", 12 characters, and the wrong word is the first one.
    let mut rows = out.lines();
    assert_eq!(
        rows.next().unwrap(),
        format!("{}^", " ".repeat(12)),
        "{out:?}"
    );
    assert_eq!(
        rows.next().unwrap(),
        "% Invalid input detected at '^' marker."
    );
}

#[test]
fn the_marker_is_under_the_second_word_when_that_is_the_wrong_one() {
    let mut net = bare();
    lines(&mut net, 3, &["enable"]);
    let out = cli(&mut net, 3, "show ipp route");
    // "R1# " is 4 characters, and "ipp" starts at 5 characters into the line.
    assert!(
        out.starts_with(&format!("{}^", " ".repeat(4 + 5))),
        "{out:?}"
    );
    assert!(out.contains("at '^' marker"), "{out:?}");
}

#[test]
fn the_marker_follows_the_word_after_do() {
    let mut net = bare();
    lines(&mut net, 3, &["enable", "configure terminal"]);
    let out = cli(&mut net, 3, "do shw ip route");
    // "R1(config)# " is 12, and "shw" starts 3 characters in.
    assert!(
        out.starts_with(&format!("{}^", " ".repeat(12 + 3))),
        "{out:?}"
    );
}

#[test]
fn a_bad_address_is_marked_at_the_address() {
    let mut net = bare();
    lines(
        &mut net,
        3,
        &["enable", "configure terminal", "interface g0/0"],
    );
    let out = cli(&mut net, 3, "ip address 10.0.0.x 255.255.255.0");
    // "R1(config-if)# " is 15, and the address starts 11 characters in.
    assert!(
        out.starts_with(&format!("{}^", " ".repeat(15 + 11))),
        "{out:?}"
    );
}

#[test]
fn show_ip_route_names_the_gateway_of_last_resort() {
    let mut net = bare();
    configure_r1(&mut net);
    lines(
        &mut net,
        3,
        &[
            "enable",
            "configure terminal",
            "ip route 0.0.0.0 0.0.0.0 10.0.0.2",
            "end",
        ],
    );
    let out = cli(&mut net, 3, "show ip route");
    assert!(
        out.contains("Gateway of last resort is 10.0.0.2 to network 0.0.0.0"),
        "{out}"
    );
    assert!(out.contains("S*   0.0.0.0/0 [1/0] via 10.0.0.2"), "{out}");
    assert!(!out.contains("is set"), "{out}");
}

#[test]
fn without_a_default_route_there_is_no_gateway_of_last_resort() {
    let mut net = bare();
    configure_r1(&mut net);
    let out = cli(&mut net, 3, "show ip route");
    assert!(out.contains("Gateway of last resort is not set"), "{out}");
}
