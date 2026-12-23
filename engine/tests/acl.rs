//! Access lists on a router.

use hopwise_engine::Network;
use serde_json::{Value, json};

fn send(net: &mut Network, value: Value) -> Value {
    serde_json::from_str(&net.apply_json(&value.to_string())).unwrap()
}

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply = send(net, value);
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

fn run(net: &mut Network, device: u32, line: &str) -> String {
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

fn snap(net: &mut Network, id: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": id}))["snapshot"].clone()
}

/// PC0 (1) and PC1 (2) at 192.168.1.10 and .11 on Switch0 (10), Router0 (20) in the middle, and
/// Server0 (3) at 192.168.3.2 behind it, with a web server on.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 3, "server", "Server0");
    add(&mut net, 10, "switch", "Switch0");
    add(&mut net, 20, "router", "Router0");
    wire(&mut net, 30, (1, "eth0"), (10, "fa0/1"));
    wire(&mut net, 31, (2, "eth0"), (10, "fa0/2"));
    wire(&mut net, 32, (20, "g0/0"), (10, "fa0/3"));
    wire(&mut net, 33, (3, "eth0"), (20, "g0/1"));
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 20, "port": "g0/0", "ip": "192.168.1.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 20, "port": "g0/1", "ip": "192.168.3.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    for (id, ip, gw) in [
        (1, "192.168.1.10", "192.168.1.1"),
        (2, "192.168.1.11", "192.168.1.1"),
        (3, "192.168.3.2", "192.168.3.1"),
    ] {
        cmd(
            &mut net,
            json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": gw, "dns": ""}),
        );
    }
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 3, "dhcp_enabled": false, "dhcp_first": "", "dhcp_size": 50,
               "http_enabled": true, "http_page": "the server"}),
    );
    net
}

/// Blocks PC0 from the server, and lets everyone else through.
fn block_pc0(net: &mut Network) -> Value {
    send(
        net,
        json!({"cmd": "set_acls", "device": 20,
               "acls": [{"name": "BLOCK", "kind": "extended", "rules": ["deny ip host 192.168.1.10 host 192.168.3.2", "permit ip any any"]}],
               "bindings": [{"port": "g0/0", "inbound": "BLOCK", "outbound": ""}]}),
    )
}

#[test]
fn without_a_list_everything_passes() {
    let mut net = lab();
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("1 received"));
}

#[test]
fn a_deny_line_blocks_one_host_and_a_permit_line_lets_the_rest_through() {
    let mut net = lab();
    let reply = block_pc0(&mut net);
    assert_eq!(reply["ok"], json!(true), "{reply}");
    let out = run(&mut net, 1, "ping -c 1 192.168.3.2");
    assert!(out.contains("Packet filtered"), "{out}");
    assert!(out.contains("0 received"), "{out}");
    assert!(run(&mut net, 2, "ping -c 1 192.168.3.2").contains("1 received"));
}

#[test]
fn a_list_ends_with_an_invisible_deny() {
    let mut net = lab();
    let reply = send(
        &mut net,
        json!({"cmd": "set_acls", "device": 20,
               "acls": [{"name": "ONLY", "kind": "extended", "rules": ["permit icmp host 192.168.1.11 any"]}],
               "bindings": [{"port": "g0/0", "inbound": "ONLY", "outbound": ""}]}),
    );
    assert_eq!(reply["ok"], json!(true), "{reply}");
    assert!(run(&mut net, 2, "ping -c 1 192.168.3.2").contains("1 received"));
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("0 received"));
}

#[test]
fn a_tcp_port_can_be_blocked_while_ping_still_works() {
    let mut net = lab();
    send(
        &mut net,
        json!({"cmd": "set_acls", "device": 20,
               "acls": [{"name": "NOWEB", "kind": "extended", "rules": ["deny tcp any any eq www", "permit ip any any"]}],
               "bindings": [{"port": "g0/0", "inbound": "NOWEB", "outbound": ""}]}),
    );
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("1 received"));
    let out = run(&mut net, 1, "curl http://192.168.3.2/");
    assert!(out.contains("curl: (28)"), "{out}");
}

#[test]
fn an_outbound_list_filters_what_leaves() {
    let mut net = lab();
    send(
        &mut net,
        json!({"cmd": "set_acls", "device": 20,
               "acls": [{"name": "OUT", "kind": "extended", "rules": ["deny icmp any host 192.168.3.2", "permit ip any any"]}],
               "bindings": [{"port": "g0/1", "inbound": "", "outbound": "OUT"}]}),
    );
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("Packet filtered"));
    // A list does not know about replies. The echo reply to the server is also ICMP for the server,
    // so the same line stops it, and the ping from the server never hears back.
    assert!(run(&mut net, 3, "ping -c 1 192.168.1.10").contains("0 received"));
}

#[test]
fn a_standard_list_looks_at_the_source_only() {
    let mut net = lab();
    send(
        &mut net,
        json!({"cmd": "set_acls", "device": 20,
               "acls": [{"name": "10", "kind": "standard", "rules": ["deny host 192.168.1.10", "permit any"]}],
               "bindings": [{"port": "g0/1", "inbound": "", "outbound": "10"}]}),
    );
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("Packet filtered"));
    assert!(run(&mut net, 2, "ping -c 1 192.168.3.2").contains("1 received"));
}

#[test]
fn a_wildcard_covers_a_range() {
    let mut net = lab();
    send(
        &mut net,
        json!({"cmd": "set_acls", "device": 20,
               "acls": [{"name": "NET", "kind": "extended", "rules": ["deny ip 192.168.1.0 0.0.0.255 any", "permit ip any any"]}],
               "bindings": [{"port": "g0/0", "inbound": "NET", "outbound": ""}]}),
    );
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("Packet filtered"));
    assert!(run(&mut net, 2, "ping -c 1 192.168.3.2").contains("Packet filtered"));
}

#[test]
fn the_counters_say_which_line_matched() {
    let mut net = lab();
    block_pc0(&mut net);
    run(&mut net, 1, "ping -c 2 192.168.3.2");
    run(&mut net, 2, "ping -c 1 192.168.3.2");
    let acls = snap(&mut net, 20)["acls"].clone();
    assert_eq!(acls[0]["rules"][0]["hits"], json!(2), "{acls}");
    assert!(acls[0]["rules"][1]["hits"].as_u64().unwrap() >= 1, "{acls}");
    let bindings = snap(&mut net, 20)["acl_bindings"].clone();
    assert_eq!(bindings[0]["port"], json!("g0/0"));
    assert_eq!(bindings[0]["inbound"], json!("BLOCK"));
}

#[test]
fn bad_lines_and_names_are_refused() {
    let mut net = lab();
    for rule in [
        "allow ip any any",
        "deny tcp any",
        "deny icmp any any eq 5",
        "deny ip 10.0.0.0 255.0.0.0 any",
        "deny ip any any extra",
    ] {
        let reply = send(
            &mut net,
            json!({"cmd": "set_acls", "device": 20, "acls": [{"name": "X", "kind": "extended", "rules": [rule]}], "bindings": []}),
        );
        assert_eq!(reply["ok"], json!(false), "{rule}: {reply}");
    }
    let reply = send(
        &mut net,
        json!({"cmd": "set_acls", "device": 20, "acls": [], "bindings": [{"port": "g0/0", "inbound": "MISSING", "outbound": ""}]}),
    );
    assert_eq!(reply["ok"], json!(false), "{reply}");
}

#[test]
fn the_command_line_builds_a_list_and_applies_it() {
    let mut net = lab();
    for line in [
        "enable",
        "configure terminal",
        "access-list 101 deny ip host 192.168.1.10 host 192.168.3.2",
        "access-list 101 permit ip any any",
        "interface g0/0",
        "ip access-group 101 in",
        "end",
    ] {
        run(&mut net, 20, line);
    }
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("Packet filtered"));
    let shown = run(&mut net, 20, "show access-lists");
    assert!(shown.contains("Extended IP access list 101"), "{shown}");
    assert!(
        shown.contains("10 deny ip host 192.168.1.10 host 192.168.3.2 (1 match)"),
        "{shown}"
    );
    let running = run(&mut net, 20, "show running-config");
    assert!(
        running.contains("access-list 101 deny ip host 192.168.1.10 host 192.168.3.2"),
        "{running}"
    );
    assert!(running.contains(" ip access-group 101 in"), "{running}");
    // Take it off the interface again.
    for line in [
        "configure terminal",
        "interface g0/0",
        "no ip access-group 101 in",
        "end",
    ] {
        run(&mut net, 20, line);
    }
    assert!(run(&mut net, 1, "ping -c 1 192.168.3.2").contains("1 received"));
}

#[test]
fn a_named_list_is_written_line_by_line() {
    let mut net = lab();
    for line in [
        "enable",
        "configure terminal",
        "ip access-list extended NOWEB",
        "deny tcp any any eq www",
        "permit ip any any",
        "exit",
        "interface g0/0",
        "ip access-group NOWEB in",
        "end",
    ] {
        run(&mut net, 20, line);
    }
    assert!(run(&mut net, 1, "curl http://192.168.3.2/").contains("curl: (28)"));
    let running = run(&mut net, 20, "show running-config");
    assert!(
        running.contains("ip access-list extended NOWEB"),
        "{running}"
    );
    assert!(running.contains(" deny tcp any any eq www"), "{running}");
    run(&mut net, 20, "configure terminal");
    let bad = run(&mut net, 20, "access-list 300 permit ip any any");
    assert!(bad.contains("list number"), "{bad}");
}

#[test]
fn the_traceroute_marks_a_filtered_hop() {
    let mut net = lab();
    block_pc0(&mut net);
    let out = run(&mut net, 1, "traceroute 192.168.3.2");
    assert!(out.contains("!X"), "{out}");
}
