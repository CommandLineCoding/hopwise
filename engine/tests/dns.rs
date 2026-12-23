//! A server that answers name lookups, and clients that ask.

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

fn set_ip(net: &mut Network, id: u32, ip: &str, gateway: &str, dns: &str) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": gateway, "dns": dns}),
    );
}

fn records(net: &mut Network, server: u32, enabled: bool, list: Value) -> Value {
    send(
        net,
        json!({"cmd": "set_services", "device": server, "dhcp_enabled": false, "dhcp_first": "", "dhcp_size": 50, "dns_enabled": enabled, "dns_records": list}),
    )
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

/// PC0 (1) at .10 and Server0 (4) at .2 on Switch0 (3). The server is the DNS server of PC0.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (4, "eth0"), (3, "fa0/2"));
    set_ip(&mut net, 1, "192.168.1.10", "", "192.168.1.2");
    set_ip(&mut net, 4, "192.168.1.2", "", "");
    let reply = records(
        &mut net,
        4,
        true,
        json!([{"name": "www.lab.local", "ip": "192.168.1.2"}, {"name": "pc0.lab.local", "ip": "192.168.1.10"}]),
    );
    assert_eq!(reply["ok"], json!(true), "{reply}");
    net
}

#[test]
fn nslookup_prints_the_address_of_a_name() {
    let mut net = lab();
    let out = run(&mut net, 1, "nslookup www.lab.local");
    assert!(out.contains("Server:\t\t192.168.1.2"), "{out}");
    assert!(out.contains("Name:\twww.lab.local"), "{out}");
    assert!(out.contains("Address: 192.168.1.2"), "{out}");
    assert!(
        out.trim_end().ends_with("pc0:~$"),
        "the prompt returns: {out}"
    );
}

#[test]
fn a_name_that_is_not_in_the_records_does_not_exist() {
    let mut net = lab();
    let out = run(&mut net, 1, "nslookup missing.lab.local");
    assert!(
        out.contains("** server can't find missing.lab.local: NXDOMAIN"),
        "{out}"
    );
}

#[test]
fn names_do_not_depend_on_case_or_a_trailing_dot() {
    let mut net = lab();
    let out = run(&mut net, 1, "nslookup WWW.Lab.Local.");
    assert!(out.contains("Address: 192.168.1.2"), "{out}");
}

#[test]
fn ping_by_name_resolves_first() {
    let mut net = lab();
    let out = run(&mut net, 1, "ping -c 2 www.lab.local");
    assert!(
        out.contains("PING www.lab.local (192.168.1.2) 56 bytes of data."),
        "{out}"
    );
    assert!(out.contains("2 sent, 2 received"), "{out}");
}

#[test]
fn ping_by_an_unknown_name_fails_with_the_usual_message() {
    let mut net = lab();
    let out = run(&mut net, 1, "ping nothing.lab.local");
    assert!(
        out.contains("ping: nothing.lab.local: Name or service not known"),
        "{out}"
    );
    assert!(out.trim_end().ends_with("pc0:~$"), "{out}");
}

#[test]
fn without_a_dns_server_a_name_cannot_be_resolved() {
    let mut net = lab();
    set_ip(&mut net, 1, "192.168.1.10", "", "");
    let out = run(&mut net, 1, "nslookup www.lab.local");
    assert!(out.contains("no DNS server is set"), "{out}");
    let out = run(&mut net, 1, "ping www.lab.local");
    assert!(
        out.contains("Temporary failure in name resolution"),
        "{out}"
    );
}

#[test]
fn a_server_with_dns_off_does_not_answer() {
    let mut net = lab();
    records(
        &mut net,
        4,
        false,
        json!([{"name": "www.lab.local", "ip": "192.168.1.2"}]),
    );
    let out = run(&mut net, 1, "nslookup www.lab.local");
    assert!(
        out.contains("connection timed out; no servers could be reached"),
        "{out}"
    );
    assert!(out.trim_end().ends_with("pc0:~$"), "{out}");
}

#[test]
fn an_address_that_nobody_has_times_out_after_two_tries() {
    let mut net = lab();
    set_ip(&mut net, 1, "192.168.1.10", "", "192.168.1.77");
    let out = run(&mut net, 1, "nslookup www.lab.local");
    assert!(out.contains("connection timed out"), "{out}");
}

#[test]
fn a_lookup_crosses_a_router() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "router", "R1");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (2, "g0/0"));
    wire(&mut net, 2, (4, "eth0"), (2, "g0/1"));
    for (port, ip) in [("g0/0", "192.168.1.1"), ("g0/1", "192.168.2.1")] {
        cmd(
            &mut net,
            json!({"cmd": "set_interface", "device": 2, "port": port, "ip": ip, "mask": "255.255.255.0", "admin_up": true}),
        );
    }
    set_ip(&mut net, 1, "192.168.1.10", "192.168.1.1", "192.168.2.2");
    set_ip(&mut net, 4, "192.168.2.2", "192.168.2.1", "");
    records(
        &mut net,
        4,
        true,
        json!([{"name": "www.lab.local", "ip": "192.168.2.2"}]),
    );
    let out = run(&mut net, 1, "ping -c 1 www.lab.local");
    assert!(out.contains("PING www.lab.local (192.168.2.2)"), "{out}");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn a_dhcp_lease_names_the_dns_server_when_dns_is_on() {
    let mut net = lab();
    add(&mut net, 5, "pc", "PC1");
    wire(&mut net, 3, (5, "eth0"), (3, "fa0/3"));
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 4, "dhcp_enabled": true, "dhcp_first": "192.168.1.100", "dhcp_size": 10, "dns_enabled": true,
               "dns_records": [{"name": "www.lab.local", "ip": "192.168.1.2"}]}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 5, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
    net.run_until_idle();
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 5}));
    assert_eq!(snap["snapshot"]["config"]["dns"], json!("192.168.1.2"));
    let out = run(&mut net, 5, "ping -c 1 www.lab.local");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn the_exchange_is_a_query_and_an_answer() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "nslookup www.lab.local"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let texts: Vec<String> = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit")
        .filter_map(|e| e["summary"].as_str().map(str::to_string))
        .filter(|s| s.starts_with("DNS"))
        .collect();
    assert!(
        texts.iter().any(|s| s == "DNS query for www.lab.local"),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|s| s == "DNS answer: www.lab.local is 192.168.1.2"),
        "{texts:?}"
    );
}

#[test]
fn records_have_to_be_valid_and_unique() {
    let mut net = lab();
    let bad_name = records(
        &mut net,
        4,
        true,
        json!([{"name": "bad name", "ip": "10.0.0.1"}]),
    );
    assert_eq!(bad_name["ok"], json!(false));
    let bad_ip = records(
        &mut net,
        4,
        true,
        json!([{"name": "a.lab", "ip": "10.0.0"}]),
    );
    assert_eq!(bad_ip["ok"], json!(false));
    let twice = records(
        &mut net,
        4,
        true,
        json!([{"name": "a.lab", "ip": "10.0.0.1"}, {"name": "A.lab", "ip": "10.0.0.2"}]),
    );
    assert_eq!(twice["ok"], json!(false));
    assert!(twice["error"].as_str().unwrap().contains("two records"));
    let dash = records(
        &mut net,
        4,
        true,
        json!([{"name": "-a.lab", "ip": "10.0.0.1"}]),
    );
    assert_eq!(dash["ok"], json!(false));
}

#[test]
fn the_snapshot_lists_the_records() {
    let mut net = lab();
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 4}));
    let rows = snap["snapshot"]["services"]["dns_records"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], json!("www.lab.local"));
    assert_eq!(snap["snapshot"]["services"]["dns_enabled"], json!(true));
}

#[test]
fn a_lookup_can_be_stopped_with_ctrl_c() {
    let mut net = lab();
    set_ip(&mut net, 1, "192.168.1.10", "", "192.168.1.77");
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "nslookup www.lab.local"}),
    );
    cmd(&mut net, json!({"cmd": "interrupt", "device": 1}));
    net.run_until_idle();
    let out = run(&mut net, 1, "hostname");
    assert!(
        out.contains("pc0"),
        "the terminal accepts commands again: {out}"
    );
}
