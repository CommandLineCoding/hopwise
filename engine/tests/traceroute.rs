//! traceroute: one router answers for each hop, and the destination ends the trace.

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

/// PC0 (1) - Router0 (2) - Server0 (3). The networks are 10.0.1.0/24 and 10.0.2.0/24.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "router", "Router0");
    add(&mut net, 3, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (2, "g0/0"));
    wire(&mut net, 2, (3, "eth0"), (2, "g0/1"));
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/0", "ip": "10.0.1.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/1", "ip": "10.0.2.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    set_ip(&mut net, 1, "10.0.1.10", "10.0.1.1", "");
    set_ip(&mut net, 3, "10.0.2.10", "10.0.2.1", "");
    net
}

#[test]
fn each_router_on_the_way_is_listed_then_the_destination() {
    let mut net = lab();
    let out = run(&mut net, 1, "traceroute 10.0.2.10");
    assert!(
        out.contains("traceroute to 10.0.2.10, 30 hops max"),
        "{out}"
    );
    assert!(out.contains(" 1  10.0.1.1  "), "{out}");
    assert!(out.contains(" 2  10.0.2.10  "), "{out}");
    assert!(out.trim_end().ends_with("pc0:~$"), "{out}");
}

#[test]
fn the_destination_on_the_same_network_is_one_hop() {
    let mut net = lab();
    let out = run(&mut net, 1, "traceroute 10.0.1.1");
    assert!(out.contains(" 1  10.0.1.1  "), "{out}");
    assert!(!out.contains(" 2 "), "{out}");
}

#[test]
fn a_router_without_a_route_ends_the_trace() {
    let mut net = lab();
    let out = run(&mut net, 1, "traceroute 172.16.0.1");
    // The router answers the first probe because its time ran out, and the second because it has no route.
    assert!(out.contains(" 1  10.0.1.1  "), "{out}");
    assert!(out.contains(" 2  10.0.1.1  !N"), "{out}");
}

#[test]
fn silence_ends_after_five_hops() {
    let mut net = lab();
    let out = run(&mut net, 1, "traceroute 10.0.1.99");
    assert!(out.contains(" 5  *"), "{out}");
    assert!(out.contains("giving up"), "{out}");
    assert!(!out.contains(" 6  *"), "{out}");
}

#[test]
fn a_name_is_looked_up_first() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 3, "dhcp_enabled": false, "dhcp_first": "", "dhcp_size": 50,
               "dns_enabled": true, "dns_records": [{"name": "www.lab.local", "ip": "10.0.2.10"}]}),
    );
    set_ip(&mut net, 1, "10.0.1.10", "10.0.1.1", "10.0.2.10");
    let out = run(&mut net, 1, "traceroute www.lab.local");
    assert!(
        out.contains("traceroute to www.lab.local (10.0.2.10)"),
        "{out}"
    );
    assert!(out.contains(" 2  10.0.2.10  "), "{out}");
}

#[test]
fn a_trace_can_be_stopped_with_ctrl_c() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "traceroute 10.0.1.99"}),
    );
    cmd(&mut net, json!({"cmd": "interrupt", "device": 1}));
    let out: String = net
        .run_until_idle()
        .terminal
        .iter()
        .map(|t| t.text.clone())
        .collect();
    assert!(out.contains("^C"), "{out}");
    assert!(!out.contains("giving up"), "{out}");
}
