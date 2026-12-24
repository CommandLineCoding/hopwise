//! Commands that a lab sheet asks students to type, on routers, switches and PCs.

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
        json!({"cmd": "connect", "link": link, "cable": "auto", "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}}),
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

fn lines(net: &mut Network, device: u32, script: &[&str]) {
    for l in script {
        cli(net, device, l);
    }
}

fn prompt(net: &mut Network, device: u32) -> String {
    cmd(net, json!({"cmd": "prompt", "device": device}))["prompt"]
        .as_str()
        .unwrap()
        .to_string()
}

/// PC0 (1) - R1 (3) - PC1 (2), with a switch (4) beside it that has PC2 (5).
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 3, "router", "R1");
    add(&mut net, 4, "switch", "S1");
    wire(&mut net, 1, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 2, (2, "eth0"), (3, "g0/1"));
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 1, "ip": "192.168.1.10", "mask": "255.255.255.0", "gateway": "192.168.1.1", "dns": ""}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 2, "ip": "192.168.2.10", "mask": "255.255.255.0", "gateway": "192.168.2.1", "dns": ""}),
    );
    lines(
        &mut net,
        3,
        &[
            "enable",
            "configure terminal",
            "interface g0/0",
            "ip address 192.168.1.1 255.255.255.0",
            "no shutdown",
            "interface g0/1",
            "ip address 192.168.2.1 255.255.255.0",
            "no shutdown",
            "end",
        ],
    );
    net
}

#[test]
fn write_memory_and_its_short_forms_are_accepted_on_a_router_and_say_what_happens() {
    let mut net = lab();
    cli(&mut net, 3, "enable");
    for line in [
        "write memory",
        "wr",
        "write",
        "copy running-config startup-config",
    ] {
        let out = cli(&mut net, 3, line);
        assert!(out.contains("[OK]"), "{line}: {out}");
        assert!(out.contains("saves the lab by itself"), "{line}: {out}");
        assert!(!out.contains("Invalid"), "{line}: {out}");
    }
}

#[test]
fn write_memory_is_accepted_on_a_switch() {
    let mut net = lab();
    cli(&mut net, 4, "enable");
    assert!(cli(&mut net, 4, "write memory").contains("[OK]"));
    assert!(cli(&mut net, 4, "copy running-config startup-config").contains("[OK]"));
}

#[test]
fn show_startup_config_prints_the_configuration() {
    let mut net = lab();
    cli(&mut net, 3, "enable");
    let out = cli(&mut net, 3, "show startup-config");
    assert!(out.contains("hostname R1"), "{out}");
    assert!(
        out.contains("ip address 192.168.1.1 255.255.255.0"),
        "{out}"
    );
    cli(&mut net, 4, "enable");
    assert!(cli(&mut net, 4, "show startup-config").contains("hostname S1"));
}

#[test]
fn show_version_works_on_a_router_and_a_switch() {
    let mut net = lab();
    let router = cli(&mut net, 3, "show version");
    assert!(router.contains("R1 uptime"), "{router}");
    assert!(router.contains("Gigabit Ethernet interfaces"), "{router}");
    let switch = cli(&mut net, 4, "show version");
    assert!(switch.contains("S1 uptime"), "{switch}");
    assert!(switch.contains("FastEthernet interfaces"), "{switch}");
}

#[test]
fn show_interfaces_has_counters_that_grow_with_traffic() {
    let mut net = lab();
    cli(&mut net, 1, "ping -c 3 192.168.2.10");
    let one = cli(&mut net, 3, "show interfaces g0/0");
    assert!(
        one.contains("GigabitEthernet0/0 is up, line protocol is up"),
        "{one}"
    );
    assert!(one.contains("Internet address is 192.168.1.1/24"), "{one}");
    let counts = |text: &str, word: &str| -> u64 {
        text.lines()
            .find(|l| l.contains(word))
            .and_then(|l| l.split_whitespace().next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    assert!(counts(&one, "packets input") >= 3, "{one}");
    assert!(counts(&one, "packets output") >= 3, "{one}");
    let all = cli(&mut net, 3, "show interfaces");
    assert!(all.contains("GigabitEthernet0/1 is up"), "{all}");
    assert!(cli(&mut net, 3, "show interfaces g9/9").contains("Invalid interface"));
}

#[test]
fn a_shut_interface_is_shown_as_administratively_down() {
    let mut net = lab();
    lines(
        &mut net,
        3,
        &[
            "enable",
            "configure terminal",
            "interface g0/1",
            "shutdown",
            "end",
        ],
    );
    assert!(cli(&mut net, 3, "show interfaces g0/1").contains("administratively down"));
}

#[test]
fn show_ip_interface_brief_works_on_a_switch() {
    let mut net = lab();
    add(&mut net, 5, "pc", "PC2");
    wire(&mut net, 9, (4, "fa0/1"), (5, "eth0")); // fa0/1 is cabled, so it is up
    let out = cli(&mut net, 4, "show ip interface brief");
    assert!(out.contains("Vlan1"), "{out}");
    assert!(out.contains("FastEthernet0/1"), "{out}");
    assert!(out.contains("FastEthernet0/2"), "{out}");
}

#[test]
fn commands_that_do_nothing_here_are_accepted_and_say_so() {
    let mut net = lab();
    lines(&mut net, 3, &["enable", "configure terminal"]);
    for (line, word) in [
        ("enable secret cisco", "login"),
        ("enable password cisco", "login"),
        ("banner motd #Keep out#", "banner"),
        ("no ip domain-lookup", "names"),
        ("service password-encryption", "encrypt"),
    ] {
        let out = cli(&mut net, 3, line);
        assert!(out.contains("% Accepted."), "{line}: {out}");
        assert!(out.to_lowercase().contains(word), "{line}: {out}");
        assert!(!out.contains("Invalid"), "{line}: {out}");
    }
    let out = cli(&mut net, 3, "line console 0");
    assert!(out.contains("no effect"), "{out}");
    assert_eq!(prompt(&mut net, 3), "R1(config-line)# ");
    for line in [
        "password cisco",
        "login",
        "logging synchronous",
        "exec-timeout 0 0",
    ] {
        assert!(cli(&mut net, 3, line).contains("% Accepted."), "{line}");
    }
    cli(&mut net, 3, "exit");
    assert_eq!(prompt(&mut net, 3), "R1(config)# ");
    assert!(cli(&mut net, 3, "line vty 0 4").contains("no effect"));
}

#[test]
fn the_same_commands_are_accepted_on_a_switch() {
    let mut net = lab();
    lines(&mut net, 4, &["enable", "configure terminal"]);
    for line in [
        "enable secret cisco",
        "banner motd #hi there#",
        "no ip domain-lookup",
        "service password-encryption",
        "line console 0",
    ] {
        let out = cli(&mut net, 4, line);
        assert!(out.contains("% Accepted."), "{line}: {out}");
    }
}

#[test]
fn interface_range_applies_a_command_to_every_port() {
    let mut net = lab();
    lines(
        &mut net,
        4,
        &["enable", "configure terminal", "vlan 10", "exit"],
    );
    cli(&mut net, 4, "interface range fa0/1 - 4");
    assert_eq!(prompt(&mut net, 4), "S1(config-if-range)# ");
    lines(
        &mut net,
        4,
        &["switchport mode access", "switchport access vlan 10", "end"],
    );
    let out = cli(&mut net, 4, "show vlan brief");
    for port in ["Fa0/1", "Fa0/2", "Fa0/3", "Fa0/4"] {
        assert!(
            out.lines().any(|l| l.contains("10") && l.contains(port)),
            "{port} is not in VLAN 10:\n{out}"
        );
    }
    assert!(
        !out.lines()
            .any(|l| l.contains("Fa0/5") && l.starts_with("10")),
        "{out}"
    );
}

#[test]
fn interface_range_takes_the_other_ways_of_writing_it() {
    let mut net = lab();
    lines(&mut net, 4, &["enable", "configure terminal"]);
    for form in [
        "interface range fa0/1-3",
        "interface range fa0/1 - fa0/3",
        "interface range fa0/1, fa0/2, fa0/3",
        "int range fa0/1 - 3",
    ] {
        let out = cli(&mut net, 4, form);
        assert!(!out.contains("Invalid"), "{form}: {out}");
        assert_eq!(prompt(&mut net, 4), "S1(config-if-range)# ", "{form}");
        cli(&mut net, 4, "exit");
    }
    assert!(cli(&mut net, 4, "interface range fa0/9 - 2").contains("Invalid range"));
    assert!(cli(&mut net, 4, "interface range banana").contains("Invalid range"));
}

#[test]
fn shutdown_in_a_range_shuts_every_port() {
    let mut net = lab();
    lines(
        &mut net,
        4,
        &[
            "enable",
            "configure terminal",
            "interface range fa0/1 - 3",
            "shutdown",
            "end",
        ],
    );
    let out = cli(&mut net, 4, "show interfaces status");
    for port in ["Fa0/1", "Fa0/2", "Fa0/3"] {
        assert!(
            out.lines()
                .any(|l| l.starts_with(port) && l.contains("disabled")),
            "{out}"
        );
    }
    assert!(
        !out.lines()
            .any(|l| l.starts_with("Fa0/4") && l.contains("disabled")),
        "{out}"
    );
}

#[test]
fn spanning_tree_vlan_priority_is_the_priority() {
    let mut net = lab();
    lines(
        &mut net,
        4,
        &[
            "enable",
            "configure terminal",
            "spanning-tree",
            "spanning-tree vlan 1 priority 4096",
            "end",
        ],
    );
    assert!(cli(&mut net, 4, "show running-config").contains("spanning-tree priority 4096"));
    lines(&mut net, 4, &["configure terminal"]);
    assert!(cli(&mut net, 4, "spanning-tree vlan 1 priority 100").contains("multiple of 4096"));
}

#[test]
fn portfast_is_accepted_and_says_it_changes_nothing() {
    let mut net = lab();
    lines(
        &mut net,
        4,
        &["enable", "configure terminal", "interface fa0/1"],
    );
    let out = cli(&mut net, 4, "spanning-tree portfast");
    assert!(out.contains("% Accepted."), "{out}");
    assert!(out.contains("already short"), "{out}");
}

#[test]
fn ipconfig_ifconfig_and_tracert_point_to_the_linux_commands() {
    let mut net = lab();
    let ipconfig = cli(&mut net, 1, "ipconfig");
    assert!(ipconfig.contains("ip addr"), "{ipconfig}");
    assert!(cli(&mut net, 1, "ifconfig").contains("ip addr"));
    assert!(cli(&mut net, 1, "tracert 192.168.2.10").contains("traceroute"));
    assert!(cli(&mut net, 1, "frobnicate").contains("command not found"));
}

fn complete(net: &mut Network, device: u32, line: &str) -> Vec<String> {
    cmd(
        net,
        json!({"cmd": "complete", "device": device, "line": line}),
    )["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn tab_completes_the_word_at_the_end_of_a_router_line() {
    let mut net = lab();
    cli(&mut net, 3, "enable");
    assert_eq!(complete(&mut net, 3, "show ip ro"), vec!["route"]);
    assert_eq!(complete(&mut net, 3, "sh"), vec!["show"]);
    let after_show = complete(&mut net, 3, "show ip ");
    assert!(
        after_show.contains(&"route".to_string()) && after_show.contains(&"arp".to_string()),
        "{after_show:?}"
    );
    assert!(
        after_show.iter().all(|w| !w.starts_with('<')),
        "{after_show:?}"
    );
    assert!(complete(&mut net, 3, "show nothing").is_empty());
}

#[test]
fn tab_follows_the_mode_of_the_router() {
    let mut net = lab();
    lines(&mut net, 3, &["enable", "configure terminal"]);
    assert_eq!(complete(&mut net, 3, "inter"), vec!["interface"]);
    assert!(complete(&mut net, 3, "route").contains(&"router".to_string()));
}

#[test]
fn tab_completes_on_a_switch_and_a_pc() {
    let mut net = lab();
    cli(&mut net, 4, "enable");
    assert_eq!(complete(&mut net, 4, "show mac a"), vec!["address-table"]);
    assert_eq!(complete(&mut net, 1, "trace"), vec!["traceroute"]);
    assert_eq!(complete(&mut net, 1, "ip li"), vec!["link"]);
    assert!(complete(&mut net, 1, "ip ").len() >= 4);
}

#[test]
fn the_words_tab_offers_are_words_enter_accepts() {
    let mut net = lab();
    cli(&mut net, 3, "enable");
    for first in complete(&mut net, 3, "") {
        // Each offered word starts a command that Enter does not call invalid input.
        let out = cli(&mut net, 3, &first);
        assert!(!out.contains("Invalid input"), "{first}: {out}");
        cli(&mut net, 3, "enable");
    }
}
