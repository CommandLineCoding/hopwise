//! Addresses that a host cannot have, the loopback address, and switching an interface off.

use hopwise_engine::Network;
use serde_json::{Value, json};

fn raw(net: &mut Network, value: Value) -> Value {
    serde_json::from_str(&net.apply_json(&value.to_string())).unwrap()
}

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply = raw(net, value);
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

fn line(net: &mut Network, device: u32, text: &str) -> String {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": text}),
    );
    net.run_until_idle()
        .terminal
        .iter()
        .filter(|t| t.device == device)
        .map(|t| t.text.clone())
        .collect()
}

fn set_ip(net: &mut Network, device: u32, ip: &str, mask: &str) -> Value {
    raw(
        net,
        json!({"cmd": "set_ip", "device": device, "ip": ip, "mask": mask, "gateway": "", "dns": ""}),
    )
}

fn two_pcs() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 3, "switch", "Switch0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (2, "eth0"), (3, "fa0/2"));
    assert_eq!(
        set_ip(&mut net, 1, "192.168.1.10", "255.255.255.0")["ok"],
        json!(true)
    );
    assert_eq!(
        set_ip(&mut net, 2, "192.168.1.11", "255.255.255.0")["ok"],
        json!(true)
    );
    net
}

#[test]
fn a_pc_refuses_addresses_no_host_can_have() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    for bad in [
        "192.168.1.0",
        "192.168.1.255",
        "127.0.0.1",
        "224.0.0.5",
        "240.1.1.1",
        "0.0.0.0",
    ] {
        let reply = set_ip(&mut net, 1, bad, "255.255.255.0");
        assert_eq!(reply["ok"], json!(false), "{bad} was accepted");
        assert!(
            reply["error"].as_str().unwrap().contains(bad),
            "{bad}: {reply}"
        );
    }
}

#[test]
fn the_reason_says_what_the_address_is_and_what_to_use() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    let reply = set_ip(&mut net, 1, "192.168.1.255", "255.255.255.0");
    let text = reply["error"].as_str().unwrap();
    assert!(text.contains("broadcast"), "{text}");
    assert!(text.contains("192.168.1.1 to 192.168.1.254"), "{text}");
}

#[test]
fn a_31_and_a_32_are_allowed_and_a_30_keeps_its_two_special_addresses() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    assert_eq!(
        set_ip(&mut net, 1, "10.0.0.0", "255.255.255.254")["ok"],
        json!(true)
    );
    assert_eq!(
        set_ip(&mut net, 1, "10.0.0.1", "255.255.255.254")["ok"],
        json!(true)
    );
    assert_eq!(
        set_ip(&mut net, 1, "10.0.0.9", "255.255.255.255")["ok"],
        json!(true)
    );
    assert_eq!(
        set_ip(&mut net, 1, "10.0.0.3", "255.255.255.252")["ok"],
        json!(false)
    );
    assert_eq!(
        set_ip(&mut net, 1, "10.0.0.1", "255.255.255.252")["ok"],
        json!(true)
    );
}

#[test]
fn the_terminal_and_a_router_refuse_them_too() {
    let mut net = two_pcs();
    let out = line(&mut net, 1, "ip addr add 192.168.1.255/24 dev eth0");
    assert!(out.contains("broadcast"), "{out}");
    assert!(line(&mut net, 1, "ip addr").contains("192.168.1.10/24"));
    add(&mut net, 5, "router", "R1");
    let reply = raw(
        &mut net,
        json!({"cmd": "set_interface", "device": 5, "port": "g0/0", "ip": "10.0.0.0", "mask": "255.255.255.0", "admin_up": true}),
    );
    assert_eq!(reply["ok"], json!(false), "{reply}");
    line(&mut net, 5, "enable");
    line(&mut net, 5, "configure terminal");
    line(&mut net, 5, "interface g0/0");
    let out = line(&mut net, 5, "ip address 10.0.0.255 255.255.255.0");
    assert!(out.contains("broadcast"), "{out}");
}

#[test]
fn a_device_answers_itself_on_loopback() {
    let mut net = two_pcs();
    let out = line(&mut net, 1, "ping -c 2 127.0.0.1");
    assert!(out.contains("2 received"), "{out}");
    assert!(!out.contains("unreachable"), "{out}");
}

#[test]
fn loopback_works_with_no_address_and_no_cable() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    let out = line(&mut net, 1, "ping -c 1 127.0.0.1");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn ip_link_set_down_stops_a_pc_and_up_brings_it_back() {
    let mut net = two_pcs();
    assert!(line(&mut net, 1, "ping -c 1 192.168.1.11").contains("1 received"));
    let out = line(&mut net, 1, "ip link set eth0 down");
    assert!(!out.contains("Usage"), "{out}");
    assert!(line(&mut net, 1, "ip link").contains("state DOWN"));
    let blocked = line(&mut net, 1, "ping -c 1 192.168.1.11");
    assert!(!blocked.contains("1 received"), "{blocked}");
    // Nothing reaches it either.
    let other = line(&mut net, 2, "ping -c 1 192.168.1.10");
    assert!(!other.contains("1 received"), "{other}");
    line(&mut net, 1, "ip link set eth0 up");
    assert!(line(&mut net, 1, "ip link").contains("state UP"));
    assert!(line(&mut net, 1, "ping -c 1 192.168.1.11").contains("1 received"));
}

#[test]
fn ip_link_names_a_device_that_does_not_exist() {
    let mut net = two_pcs();
    let out = line(&mut net, 1, "ip link set eth9 down");
    assert!(out.contains("Cannot find device"), "{out}");
}
