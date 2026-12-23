//! Serial ports on a router, and the serial cable.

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

fn router(net: &mut Network, id: u32, name: &str, serial: u32) {
    cmd(
        net,
        json!({"cmd": "add_device", "id": id, "kind": "router", "name": name, "ports": 2, "serial": serial}),
    );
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

fn wire(net: &mut Network, link: u32, cable: &str, a: (u32, &str), b: (u32, &str)) -> Value {
    send(
        net,
        json!({
            "cmd": "connect", "link": link, "cable": cable,
            "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}
        }),
    )
}

fn iface(net: &mut Network, id: u32, port: &str, ip: &str, mask: &str) {
    cmd(
        net,
        json!({"cmd": "set_interface", "device": id, "port": port, "ip": ip, "mask": mask, "admin_up": true}),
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

/// PC0 (1) - R1 (3) =serial= R2 (4) - PC1 (2), with static routes.
fn lab(serial_cable: &str) -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.2.10", "192.168.2.1");
    router(&mut net, 3, "R1", 1);
    router(&mut net, 4, "R2", 1);
    iface(&mut net, 3, "g0/0", "192.168.1.1", "255.255.255.0");
    iface(&mut net, 3, "s0/0", "10.0.0.1", "255.255.255.252");
    iface(&mut net, 4, "g0/0", "192.168.2.1", "255.255.255.0");
    iface(&mut net, 4, "s0/0", "10.0.0.2", "255.255.255.252");
    wire(&mut net, 10, "auto", (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 11, "auto", (2, "eth0"), (4, "g0/0"));
    let reply = wire(&mut net, 12, serial_cable, (3, "s0/0"), (4, "s0/0"));
    assert_eq!(reply["ok"], json!(true), "{reply}");
    cmd(
        &mut net,
        json!({"cmd": "add_static_route", "device": 3, "network": "192.168.2.0", "mask": "255.255.255.0", "next_hop": "10.0.0.2"}),
    );
    cmd(
        &mut net,
        json!({"cmd": "add_static_route", "device": 4, "network": "192.168.1.0", "mask": "255.255.255.0", "next_hop": "10.0.0.1"}),
    );
    net
}

#[test]
fn a_router_has_serial_ports_after_its_gigabit_ports() {
    let mut net = Network::new();
    router(&mut net, 3, "R1", 2);
    let ports: Vec<String> = serde_json::from_value(
        cmd(&mut net, json!({"cmd": "snapshot", "device": 3}))["snapshot"]["interfaces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["port"].clone())
            .collect::<Vec<_>>()
            .into(),
    )
    .unwrap();
    assert_eq!(ports, vec!["g0/0", "g0/1", "s0/0", "s0/1"]);
}

#[test]
fn auto_picks_the_serial_cable_between_serial_ports() {
    let mut net = lab("auto");
    let reply = cmd(&mut net, json!({"cmd": "snapshot", "device": 3}));
    let serial = reply["snapshot"]["interfaces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["port"] == "s0/0")
        .unwrap()
        .clone();
    assert_eq!(serial["link_up"], json!(true));
}

#[test]
fn a_ping_crosses_a_serial_line() {
    let mut net = lab("serial");
    let out = run(&mut net, 1, "ping -c 1 192.168.2.10");
    assert!(out.contains("1 received"), "{out}");
    // The serial line is slower than a LAN cable, so the round trip is longer.
    let ms: f64 = out
        .split("time=")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(ms >= 8.0, "{out}");
}

#[test]
fn an_ethernet_cable_does_not_bring_a_serial_link_up() {
    for cable in ["straight", "cross"] {
        let mut net = lab(cable);
        let out = run(&mut net, 1, "ping -c 1 192.168.2.10");
        assert!(out.contains("0 received"), "{cable}: {out}");
    }
}

#[test]
fn a_serial_cable_does_not_work_on_ethernet_ports() {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "");
    router(&mut net, 3, "R1", 1);
    wire(&mut net, 10, "serial", (1, "eth0"), (3, "g0/0"));
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 3}))["snapshot"].clone();
    assert_eq!(snap["interfaces"][0]["link_up"], json!(false));
}

#[test]
fn a_serial_port_is_set_up_from_the_command_line() {
    let mut net = lab("serial");
    for line in [
        "enable",
        "configure terminal",
        "interface s0/0",
        "clock rate 64000",
        "encapsulation ppp",
        "ip address 10.0.0.5 255.255.255.252",
        "end",
    ] {
        run(&mut net, 3, line);
    }
    let brief = run(&mut net, 3, "show ip interface brief");
    assert!(brief.contains("Serial0/0"), "{brief}");
    assert!(brief.contains("10.0.0.5"), "{brief}");
    let running = run(&mut net, 3, "show running-config");
    assert!(running.contains("interface Serial0/0"), "{running}");
    run(&mut net, 3, "configure terminal");
    run(&mut net, 3, "interface g0/0");
    let refused = run(&mut net, 3, "clock rate 64000");
    assert!(refused.contains("serial interface"), "{refused}");
}

#[test]
fn only_a_router_has_serial_ports() {
    let mut net = Network::new();
    let reply = send(
        &mut net,
        json!({"cmd": "add_device", "id": 1, "kind": "pc", "name": "PC0", "serial": 1}),
    );
    assert_eq!(reply["ok"], json!(false), "{reply}");
}

#[test]
fn rip_runs_over_a_serial_line() {
    let mut net = lab("serial");
    cmd(
        &mut net,
        json!({"cmd": "remove_static_route", "device": 3, "index": 0}),
    );
    cmd(
        &mut net,
        json!({"cmd": "remove_static_route", "device": 4, "index": 0}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_rip", "device": 3, "enabled": true, "networks": ["192.168.1.0", "10.0.0.0"]}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_rip", "device": 4, "enabled": true, "networks": ["192.168.2.0", "10.0.0.0"]}),
    );
    net.run_until_idle();
    let out = run(&mut net, 1, "ping -c 1 192.168.2.10");
    assert!(out.contains("1 received"), "{out}");
}
