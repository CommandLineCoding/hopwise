//! The Internet cloud: public addresses, public sites, and a gateway for what is plugged in.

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

fn set_cloud(net: &mut Network, range: &str, dhcp: bool, sites: Value) -> Value {
    send(
        net,
        json!({"cmd": "set_cloud", "device": 4, "range": range, "dhcp": dhcp, "sites": sites}),
    )
}

fn sites() -> Value {
    json!([{"name": "example.org", "ip": "198.51.100.10"}, {"name": "news.example", "ip": "198.51.100.20"}])
}

/// PC0 (1) behind Home (2), whose internet port is on Internet0 (4), with Server0 (3) beside it.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "wireless_router", "Home");
    add(&mut net, 3, "server", "Server0");
    add(&mut net, 4, "cloud", "Internet0");
    cmd(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "192.168.0.1", "mask": "255.255.255.0",
               "pool_enabled": true, "pool_first": "192.168.0.100", "pool_size": 20}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 3, "ip": "203.0.113.10", "mask": "255.255.255.0", "gateway": "203.0.113.1", "dns": ""}),
    );
    assert_eq!(
        set_cloud(&mut net, "203.0.113.0/24", true, sites())["ok"],
        json!(true)
    );
    wire(&mut net, 1, (1, "eth0"), (2, "lan1"));
    wire(&mut net, 2, (2, "internet"), (4, "port1"));
    wire(&mut net, 3, (3, "eth0"), (4, "port2"));
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 1, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
    net.run_until_idle();
    net
}

#[test]
fn the_cloud_gives_a_router_a_public_address_and_a_gateway() {
    let mut net = lab();
    let home = snap(&mut net, 2);
    assert_eq!(home["wan_state"], json!("bound"));
    assert_eq!(home["wan_ip"], json!("203.0.113.100"));
    assert_eq!(home["dns"], json!("203.0.113.1"));
}

#[test]
fn a_host_behind_the_router_reaches_a_server_on_the_cloud() {
    let mut net = lab();
    let out = run(&mut net, 1, "ping -c 1 203.0.113.10");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn a_public_site_answers_a_name_lookup_and_ping() {
    let mut net = lab();
    let out = run(&mut net, 1, "nslookup example.org");
    assert!(out.contains("Address: 198.51.100.10"), "{out}");
    let out = run(&mut net, 1, "ping -c 2 example.org");
    assert!(out.contains("PING example.org (198.51.100.10)"), "{out}");
    assert!(out.contains("2 sent, 2 received"), "{out}");
    let out = run(&mut net, 1, "ping -c 1 198.51.100.20");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn a_name_that_is_not_a_public_site_does_not_exist() {
    let mut net = lab();
    let out = run(&mut net, 1, "nslookup nothing.example");
    assert!(out.contains("NXDOMAIN"), "{out}");
}

#[test]
fn a_server_on_the_cloud_reaches_a_site_through_the_gateway() {
    let mut net = lab();
    let out = run(&mut net, 3, "ping -c 1 198.51.100.10");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn the_cloud_itself_answers_ping_on_its_gateway_address() {
    let mut net = lab();
    let out = run(&mut net, 3, "ping -c 1 203.0.113.1");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn with_dhcp_off_the_router_gets_no_address() {
    let mut net = lab();
    assert_eq!(
        set_cloud(&mut net, "203.0.113.0/24", false, sites())["ok"],
        json!(true)
    );
    cmd(&mut net, json!({"cmd": "disconnect", "link": 2}));
    wire(&mut net, 4, (2, "internet"), (4, "port1"));
    net.run_until_idle();
    assert_eq!(snap(&mut net, 2)["wan_state"], json!("failed"));
}

#[test]
fn the_snapshot_lists_the_range_the_sites_and_the_leases() {
    let mut net = lab();
    let c = snap(&mut net, 4);
    assert_eq!(c["kind"], json!("cloud"));
    assert_eq!(c["range"], json!("203.0.113.0/24"));
    assert_eq!(c["dhcp_enabled"], json!(true));
    assert_eq!(c["sites"].as_array().unwrap().len(), 2);
    assert_eq!(c["leases"].as_array().unwrap().len(), 1);
    assert_eq!(c["leases"][0]["ip"], json!("203.0.113.100"));
}

#[test]
fn a_site_can_be_added_and_the_range_can_change() {
    let mut net = lab();
    let reply = set_cloud(
        &mut net,
        "203.0.113.0/24",
        true,
        json!([{"name": "example.org", "ip": "198.51.100.10"}, {"name": "shop.example", "ip": "198.51.100.30"}]),
    );
    assert_eq!(reply["ok"], json!(true));
    let out = run(&mut net, 1, "nslookup shop.example");
    assert!(out.contains("Address: 198.51.100.30"), "{out}");
}

#[test]
fn settings_are_checked() {
    let mut net = lab();
    let inside = set_cloud(
        &mut net,
        "203.0.113.0/24",
        true,
        json!([{"name": "a.example", "ip": "203.0.113.50"}]),
    );
    assert_eq!(inside["ok"], json!(false));
    assert!(inside["error"].as_str().unwrap().contains("outside"));
    assert_eq!(
        set_cloud(&mut net, "203.0.113.0", true, sites())["ok"],
        json!(false)
    );
    assert_eq!(
        set_cloud(&mut net, "10.0.0.0/8", true, sites())["ok"],
        json!(false)
    );
    assert_eq!(
        set_cloud(
            &mut net,
            "203.0.113.0/24",
            true,
            json!([{"name": "bad name", "ip": "1.2.3.4"}])
        )["ok"],
        json!(false)
    );
    let twice = set_cloud(
        &mut net,
        "203.0.113.0/24",
        true,
        json!([{"name": "a.example", "ip": "1.2.3.4"}, {"name": "A.example", "ip": "1.2.3.5"}]),
    );
    assert_eq!(twice["ok"], json!(false));
    let not_cloud = send(
        &mut net,
        json!({"cmd": "set_cloud", "device": 1, "range": "203.0.113.0/24", "dhcp": true, "sites": []}),
    );
    assert_eq!(not_cloud["ok"], json!(false));
}

#[test]
fn either_cable_works_to_the_cloud() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 4, "cloud", "Internet0");
    add(&mut net, 5, "switch", "Switch0");
    let a = send(
        &mut net,
        json!({"cmd": "connect", "link": 1, "cable": "cross", "a": {"device": 1, "port": "eth0"}, "b": {"device": 4, "port": "port1"}}),
    );
    assert_eq!(a["up"], json!(true));
    let b = send(
        &mut net,
        json!({"cmd": "connect", "link": 2, "cable": "straight", "a": {"device": 5, "port": "fa0/1"}, "b": {"device": 4, "port": "port2"}}),
    );
    assert_eq!(b["up"], json!(true));
}

#[test]
fn a_pc_can_use_the_cloud_as_its_provider_directly() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 4, "cloud", "Internet0");
    wire(&mut net, 1, (1, "eth0"), (4, "port1"));
    assert_eq!(
        set_cloud(&mut net, "203.0.113.0/24", true, sites())["ok"],
        json!(true)
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 1, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
    net.run_until_idle();
    let c = snap(&mut net, 1)["config"].clone();
    assert_eq!(c["ip"], json!("203.0.113.100"));
    assert_eq!(c["gateway"], json!("203.0.113.1"));
    let out = run(&mut net, 1, "ping -c 1 example.org");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn the_router_passes_queries_on_once_the_internet_side_is_up() {
    let mut net = lab();
    let c = snap(&mut net, 1)["config"].clone();
    assert_eq!(c["dns"], json!("192.168.0.1"), "clients ask the router");
    cmd(&mut net, json!({"cmd": "disconnect", "link": 2}));
    let out = run(&mut net, 1, "nslookup example.org");
    assert!(out.contains("timed out"), "no upstream yet: {out}");
    wire(&mut net, 5, (2, "internet"), (4, "port3"));
    net.run_until_idle();
    let out = run(&mut net, 1, "nslookup example.org");
    assert!(out.contains("Address: 198.51.100.10"), "{out}");
    // The answer came from the router, which the client asked.
    assert!(out.contains("Server:\t\t192.168.0.1"), "{out}");
}
