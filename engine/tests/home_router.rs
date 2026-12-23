//! A router with a DHCP client on the internet side, a DHCP server on the home side, and NAT.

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

fn snap(net: &mut Network, id: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": id}))["snapshot"].clone()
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

fn dhcp(net: &mut Network, id: u32) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
}

/// PC0 (1) behind Home (2), whose internet side (g0/1) leads to Server0 (3) at 203.0.113.10.
/// The server hands out addresses on the internet side and names itself as DNS.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "router", "Home");
    add(&mut net, 3, "server", "Server0");
    cmd(
        &mut net,
        json!({"cmd": "make_home", "device": 2, "lan": "g0/0", "wan": "g0/1"}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/0", "ip": "192.168.0.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_home_pool", "device": 2, "enabled": true, "first": "192.168.0.100", "size": 20}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 3, "ip": "203.0.113.10", "mask": "255.255.255.0", "gateway": "203.0.113.10", "dns": ""}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 3, "dhcp_enabled": true, "dhcp_first": "203.0.113.100", "dhcp_size": 10,
               "dns_enabled": true, "dns_records": [{"name": "example.org", "ip": "203.0.113.10"}]}),
    );
    wire(&mut net, 1, (1, "eth0"), (2, "g0/0"));
    wire(&mut net, 2, (3, "eth0"), (2, "g0/1"));
    net.run_until_idle();
    net
}

#[test]
fn the_internet_side_gets_an_address_and_a_default_route() {
    let mut net = lab();
    let s = snap(&mut net, 2);
    assert_eq!(s["home"]["wan_state"], json!("bound"));
    assert_eq!(s["home"]["wan_ip"], json!("203.0.113.100"));
    let routes = s["routes"].as_array().unwrap();
    assert!(
        routes
            .iter()
            .any(|r| r["network"] == json!("0.0.0.0/0") && r["next_hop"] == json!("203.0.113.10")),
        "{routes:?}"
    );
}

#[test]
fn the_home_side_hands_out_addresses_with_the_router_as_gateway() {
    let mut net = lab();
    dhcp(&mut net, 1);
    net.run_until_idle();
    let c = snap(&mut net, 1)["config"].clone();
    assert_eq!(c["ip"], json!("192.168.0.100"));
    assert_eq!(c["gateway"], json!("192.168.0.1"));
    assert_eq!(c["mask"], json!("255.255.255.0"));
    // Clients are told to ask the router, which passes queries on to the internet side's DNS server.
    assert_eq!(c["dns"], json!("192.168.0.1"));
    let s = snap(&mut net, 2);
    assert_eq!(s["home"]["leases"].as_array().unwrap().len(), 1);
}

#[test]
fn a_host_inside_can_ping_outside_and_the_source_is_translated() {
    let mut net = lab();
    dhcp(&mut net, 1);
    net.run_until_idle();
    let out = run(&mut net, 1, "ping -c 2 203.0.113.10");
    assert!(out.contains("2 sent, 2 received"), "{out}");
    // The server saw the router's outside address, never the private one.
    let server = snap(&mut net, 3);
    let arp: Vec<String> = server["arp"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ip"].as_str().unwrap().to_string())
        .collect();
    assert!(arp.contains(&"203.0.113.100".to_string()), "{arp:?}");
    assert!(!arp.iter().any(|ip| ip.starts_with("192.168.")), "{arp:?}");
    let nat = snap(&mut net, 2)["home"]["nat"].clone();
    assert_eq!(nat.as_array().unwrap().len(), 1, "{nat}");
    assert_eq!(nat[0]["protocol"], json!("ICMP"));
    assert!(
        nat[0]["inside"]
            .as_str()
            .unwrap()
            .starts_with("192.168.0.100:")
    );
    assert!(
        nat[0]["outside"]
            .as_str()
            .unwrap()
            .starts_with("203.0.113.100:")
    );
}

#[test]
fn something_outside_cannot_start_a_conversation() {
    let mut net = lab();
    dhcp(&mut net, 1);
    net.run_until_idle();
    // Server0 pings the router's outside address: no entry, so it is dropped.
    let out = run(&mut net, 3, "ping -c 1 203.0.113.100");
    assert!(out.contains("0 received"), "{out}");
    let nat = snap(&mut net, 2)["home"]["nat"].clone();
    assert_eq!(nat.as_array().unwrap().len(), 0);
}

#[test]
fn a_name_lookup_crosses_nat() {
    let mut net = lab();
    dhcp(&mut net, 1);
    net.run_until_idle();
    let out = run(&mut net, 1, "nslookup example.org");
    assert!(out.contains("Address: 203.0.113.10"), "{out}");
    let out = run(&mut net, 1, "ping -c 1 example.org");
    assert!(out.contains("1 sent, 1 received"), "{out}");
    let nat = snap(&mut net, 2)["home"]["nat"].clone();
    assert!(
        nat.as_array()
            .unwrap()
            .iter()
            .any(|e| e["protocol"] == json!("UDP")),
        "{nat}"
    );
}

#[test]
fn two_hosts_inside_share_one_outside_address() {
    let mut net = lab();
    add(&mut net, 4, "pc", "PC1");
    add(&mut net, 5, "switch", "Switch0");
    // Move PC0 and PC1 behind a switch on the home side.
    cmd(&mut net, json!({"cmd": "disconnect", "link": 1}));
    wire(&mut net, 3, (2, "g0/0"), (5, "fa0/1"));
    wire(&mut net, 4, (1, "eth0"), (5, "fa0/2"));
    wire(&mut net, 5, (4, "eth0"), (5, "fa0/3"));
    dhcp(&mut net, 1);
    dhcp(&mut net, 4);
    net.run_until_idle();
    assert!(run(&mut net, 1, "ping -c 1 203.0.113.10").contains("1 received"));
    assert!(run(&mut net, 4, "ping -c 1 203.0.113.10").contains("1 received"));
    let nat = snap(&mut net, 2)["home"]["nat"].clone();
    assert_eq!(nat.as_array().unwrap().len(), 2, "{nat}");
    let a = nat[0]["outside"].as_str().unwrap();
    let b = nat[1]["outside"].as_str().unwrap();
    assert_ne!(a, b, "the two entries differ by their identifier");
    assert!(a.starts_with("203.0.113.100:") && b.starts_with("203.0.113.100:"));
}

#[test]
fn taking_the_internet_cable_away_clears_the_address_and_the_route() {
    let mut net = lab();
    cmd(&mut net, json!({"cmd": "disconnect", "link": 2}));
    let s = snap(&mut net, 2);
    assert_eq!(s["home"]["wan_state"], json!("idle"));
    assert_eq!(s["home"]["wan_ip"], json!(""));
    let routes = s["routes"].as_array().unwrap();
    assert!(
        !routes.iter().any(|r| r["network"] == json!("0.0.0.0/0")),
        "{routes:?}"
    );
}

#[test]
fn with_no_dhcp_server_outside_the_router_gives_up_and_the_simulation_ends() {
    let mut net = Network::new();
    add(&mut net, 2, "router", "Home");
    add(&mut net, 3, "pc", "PC9");
    cmd(
        &mut net,
        json!({"cmd": "make_home", "device": 2, "lan": "g0/0", "wan": "g0/1"}),
    );
    wire(&mut net, 1, (3, "eth0"), (2, "g0/1"));
    net.run_until_idle();
    assert_eq!(snap(&mut net, 2)["home"]["wan_state"], json!("failed"));
}

#[test]
fn only_a_router_can_be_a_home_router() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    let reply = send(
        &mut net,
        json!({"cmd": "make_home", "device": 1, "lan": "g0/0", "wan": "g0/1"}),
    );
    assert_eq!(reply["ok"], json!(false));
    add(&mut net, 2, "router", "R");
    let same = send(
        &mut net,
        json!({"cmd": "make_home", "device": 2, "lan": "g0/0", "wan": "g0/0"}),
    );
    assert_eq!(same["ok"], json!(false));
}

#[test]
fn an_ordinary_router_is_unchanged() {
    let mut net = Network::new();
    add(&mut net, 2, "router", "R");
    assert!(snap(&mut net, 2)["home"].is_null());
}
