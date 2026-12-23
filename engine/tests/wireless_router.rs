//! A home router with a switch and a radio in one box.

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

fn wire(net: &mut Network, link: u32, cable: &str, a: (u32, &str), b: (u32, &str)) -> Value {
    send(
        net,
        json!({
            "cmd": "connect", "link": link, "cable": cable,
            "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}
        }),
    )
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

fn at(net: &mut Network, id: u32, x: f64, y: f64) {
    cmd(
        net,
        json!({"cmd": "set_position", "device": id, "x": x, "y": y}),
    );
}

/// Home (2) with its internet port on Server0 (3), a PC (1) on lan1, and a Wi-Fi laptop (5) in range.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "wireless_router", "Home");
    add(&mut net, 3, "server", "Server0");
    cmd(
        &mut net,
        json!({"cmd": "add_device", "id": 5, "kind": "laptop", "name": "Laptop0", "wifi": "only"}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "192.168.0.1", "mask": "255.255.255.0",
               "pool_enabled": true, "pool_first": "192.168.0.100", "pool_size": 20}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_access_point", "device": 2, "ssid": "home-wifi", "channel": 6, "security": "wpa2", "passphrase": "home-secret"}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 3, "ip": "203.0.113.10", "mask": "255.255.255.0", "gateway": "", "dns": ""}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 3, "dhcp_enabled": true, "dhcp_first": "203.0.113.100", "dhcp_size": 10,
               "dns_enabled": true, "dns_records": [{"name": "example.org", "ip": "203.0.113.10"}]}),
    );
    at(&mut net, 2, 0.0, 0.0);
    at(&mut net, 5, 120.0, 0.0);
    assert_eq!(
        wire(&mut net, 1, "auto", (1, "eth0"), (2, "lan1"))["ok"],
        json!(true)
    );
    assert_eq!(
        wire(&mut net, 2, "auto", (3, "eth0"), (2, "internet"))["ok"],
        json!(true)
    );
    net.run_until_idle();
    net
}

#[test]
fn the_box_has_an_internet_port_and_four_lan_ports() {
    let mut net = Network::new();
    add(&mut net, 2, "wireless_router", "Home");
    let reply = send(
        &mut net,
        json!({"cmd": "connect", "link": 1, "cable": "auto", "a": {"device": 2, "port": "lan5"}, "b": {"device": 2, "port": "internet"}}),
    );
    assert_eq!(reply["ok"], json!(false));
}

#[test]
fn either_cable_works_and_auto_picks_straight() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "wireless_router", "Home");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "router", "R");
    let auto = wire(&mut net, 1, "auto", (1, "eth0"), (2, "lan1"));
    assert_eq!(auto["cable"], json!("straight"));
    assert_eq!(auto["up"], json!(true));
    let cross = wire(&mut net, 2, "cross", (3, "fa0/1"), (2, "lan2"));
    assert_eq!(
        cross["up"],
        json!(true),
        "a home router adapts to the cable"
    );
    let straight_to_router = wire(&mut net, 3, "straight", (4, "g0/0"), (2, "internet"));
    assert_eq!(straight_to_router["up"], json!(true));
}

#[test]
fn a_wired_pc_gets_an_address_and_reaches_the_internet() {
    let mut net = lab();
    dhcp(&mut net, 1);
    net.run_until_idle();
    let c = snap(&mut net, 1)["config"].clone();
    assert_eq!(c["ip"], json!("192.168.0.100"));
    assert_eq!(c["gateway"], json!("192.168.0.1"));
    let out = run(&mut net, 1, "ping -c 2 203.0.113.10");
    assert!(out.contains("2 sent, 2 received"), "{out}");
    let home = snap(&mut net, 2);
    assert_eq!(home["wan_state"], json!("bound"));
    assert_eq!(home["wan_ip"], json!("203.0.113.100"));
    assert_eq!(home["nat"].as_array().unwrap().len(), 1);
}

#[test]
fn the_router_answers_ping_on_its_home_address() {
    let mut net = lab();
    dhcp(&mut net, 1);
    net.run_until_idle();
    let out = run(&mut net, 1, "ping -c 1 192.168.0.1");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn a_laptop_joins_by_wifi_and_reaches_the_internet() {
    let mut net = lab();
    dhcp(&mut net, 5);
    cmd(
        &mut net,
        json!({"cmd": "set_wifi", "device": 5, "ssid": "home-wifi", "passphrase": "home-secret"}),
    );
    net.run_until_idle();
    let laptop = snap(&mut net, 5);
    assert_eq!(laptop["wifi"]["status"], json!("joined"));
    assert_eq!(laptop["wifi"]["ap"], json!("Home"));
    assert_eq!(laptop["config"]["ip"], json!("192.168.0.100"));
    let out = run(&mut net, 5, "ping -c 1 203.0.113.10");
    assert!(out.contains("1 sent, 1 received"), "{out}");
    let home = snap(&mut net, 2);
    assert_eq!(home["clients"].as_array().unwrap().len(), 1);
    assert_eq!(home["leases"].as_array().unwrap().len(), 1);
}

#[test]
fn a_wired_pc_and_a_wifi_laptop_share_the_home_network_without_nat() {
    let mut net = lab();
    dhcp(&mut net, 1);
    dhcp(&mut net, 5);
    cmd(
        &mut net,
        json!({"cmd": "set_wifi", "device": 5, "ssid": "home-wifi", "passphrase": "home-secret"}),
    );
    net.run_until_idle();
    let laptop_ip = snap(&mut net, 5)["config"]["ip"]
        .as_str()
        .unwrap()
        .to_string();
    let out = run(&mut net, 1, &format!("ping -c 1 {laptop_ip}"));
    assert!(out.contains("1 sent, 1 received"), "{out}");
    assert_eq!(
        snap(&mut net, 2)["nat"].as_array().unwrap().len(),
        0,
        "traffic inside the home does not use NAT"
    );
}

#[test]
fn the_wrong_passphrase_keeps_a_laptop_out() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_wifi", "device": 5, "ssid": "home-wifi", "passphrase": "not-it-at-all"}),
    );
    assert_eq!(snap(&mut net, 5)["wifi"]["status"], json!("wrong_key"));
}

#[test]
fn a_name_lookup_from_the_laptop_works_through_the_box() {
    let mut net = lab();
    dhcp(&mut net, 5);
    cmd(
        &mut net,
        json!({"cmd": "set_wifi", "device": 5, "ssid": "home-wifi", "passphrase": "home-secret"}),
    );
    net.run_until_idle();
    let out = run(&mut net, 5, "ping -c 1 example.org");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn the_pool_has_to_fit_the_home_network() {
    let mut net = lab();
    let bad = send(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "192.168.0.1", "mask": "255.255.255.0",
               "pool_enabled": true, "pool_first": "10.0.0.5", "pool_size": 10}),
    );
    assert_eq!(bad["ok"], json!(false));
    let none = send(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "", "mask": "",
               "pool_enabled": true, "pool_first": "192.168.0.100", "pool_size": 10}),
    );
    assert_eq!(none["ok"], json!(false));
    let off = send(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "192.168.5.1", "mask": "255.255.255.0",
               "pool_enabled": false, "pool_first": "192.168.5.100", "pool_size": 10}),
    );
    assert_eq!(off["ok"], json!(true));
    assert_eq!(off["snapshot"]["lan"]["address"], json!("192.168.5.1"));
}

#[test]
fn only_a_wireless_router_has_a_home_network() {
    let mut net = lab();
    let reply = send(
        &mut net,
        json!({"cmd": "set_home_router", "device": 1, "address": "192.168.0.1", "mask": "", "pool_enabled": false, "pool_first": "", "pool_size": 10}),
    );
    assert_eq!(reply["ok"], json!(false));
}

#[test]
fn a_pdu_can_be_sent_to_the_router() {
    let mut net = lab();
    dhcp(&mut net, 1);
    net.run_until_idle();
    let reply = cmd(&mut net, json!({"cmd": "send_pdu", "src": 1, "dst": 2}));
    assert!(reply["pdu"].is_number());
    let update = net.run_until_idle();
    let pdus = update.pdus.unwrap();
    assert_eq!(
        serde_json::to_value(pdus[0].status).unwrap(),
        json!("successful")
    );
}
