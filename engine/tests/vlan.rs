//! VLANs on a switch, trunks, and a router on a stick.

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

fn set_ip(net: &mut Network, id: u32, ip: &str, gw: &str) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": gw, "dns": ""}),
    );
}

fn port(net: &mut Network, port: &str, mode: &str, vlan: u16, allowed: &[u16]) {
    cmd(
        net,
        json!({"cmd": "set_switchport", "device": 10, "port": port, "mode": mode, "vlan": vlan, "allowed": allowed}),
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

/// PC0 (1) and PC2 (3) in VLAN 10, PC1 (2) in VLAN 20, all on Switch0 (10). Router0 (11) hangs
/// off a trunk on fa0/24 with a sub-interface for each VLAN. All PCs use .10, .11, .12 in their own /24.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 3, "pc", "PC2");
    add(&mut net, 10, "switch", "Switch0");
    add(&mut net, 11, "router", "Router0");
    wire(&mut net, 20, (1, "eth0"), (10, "fa0/1"));
    wire(&mut net, 21, (2, "eth0"), (10, "fa0/2"));
    wire(&mut net, 22, (3, "eth0"), (10, "fa0/3"));
    wire(&mut net, 23, (11, "g0/0"), (10, "fa0/24"));
    cmd(
        &mut net,
        json!({"cmd": "set_vlans", "device": 10, "vlans": [{"id": 10, "name": "sales"}, {"id": 20, "name": "lab"}]}),
    );
    port(&mut net, "fa0/1", "access", 10, &[]);
    port(&mut net, "fa0/2", "access", 20, &[]);
    port(&mut net, "fa0/3", "access", 10, &[]);
    port(&mut net, "fa0/24", "trunk", 1, &[]);
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 11, "port": "g0/0", "ip": "", "mask": "", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_subinterface", "device": 11, "port": "g0/0.10", "vlan": 10, "ip": "192.168.10.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_subinterface", "device": 11, "port": "g0/0.20", "vlan": 20, "ip": "192.168.20.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    set_ip(&mut net, 1, "192.168.10.10", "192.168.10.1");
    set_ip(&mut net, 3, "192.168.10.12", "192.168.10.1");
    set_ip(&mut net, 2, "192.168.20.11", "192.168.20.1");
    net
}

#[test]
fn hosts_in_one_vlan_reach_each_other() {
    let mut net = lab();
    let out = run(&mut net, 1, "ping -c 1 192.168.10.12");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn a_broadcast_stays_in_its_vlan() {
    let mut net = lab();
    run(&mut net, 1, "ping -c 1 192.168.10.12");
    // PC1 is in VLAN 20 and has seen no frame from PC0.
    let traffic = snap(&mut net, 2)["traffic"].clone();
    assert_eq!(traffic.as_array().unwrap().len(), 0, "{traffic}");
    let sw = snap(&mut net, 10);
    let macs = sw["mac_table"].as_array().unwrap();
    assert!(macs.iter().all(|m| m["vlan"] == json!(10)), "{macs:?}");
}

#[test]
fn two_vlans_with_one_subnet_cannot_talk_without_a_router() {
    let mut net = lab();
    // PC1 gets an address in PC0's subnet but stays in VLAN 20.
    set_ip(&mut net, 2, "192.168.10.11", "");
    let out = run(&mut net, 1, "ping -c 1 192.168.10.11");
    assert!(out.contains("0 received"), "{out}");
}

#[test]
fn a_router_on_a_stick_joins_two_vlans() {
    let mut net = lab();
    let out = run(&mut net, 1, "ping -c 1 192.168.20.11");
    assert!(out.contains("1 received"), "{out}");
    assert!(out.contains("ttl=63"), "{out}");
}

#[test]
fn the_trunk_carries_tags_and_the_access_ports_do_not() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.20.11"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let on_trunk: Vec<&Value> = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["link"] == json!(23))
        .collect();
    assert!(!on_trunk.is_empty());
    assert!(
        on_trunk
            .iter()
            .all(|e| e["frame"]["ethernet"]["vlan"].is_number()),
        "{on_trunk:?}"
    );
    let on_access = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["link"] == json!(20))
        .all(|e| e["frame"]["ethernet"]["vlan"].is_null());
    assert!(on_access);
}

#[test]
fn a_trunk_that_leaves_out_a_vlan_breaks_the_route() {
    let mut net = lab();
    port(&mut net, "fa0/24", "trunk", 1, &[10]);
    let out = run(&mut net, 1, "ping -c 1 192.168.20.11");
    assert!(out.contains("0 received"), "{out}");
    let out = run(&mut net, 1, "ping -c 1 192.168.10.1");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn a_port_in_a_vlan_that_does_not_exist_carries_nothing() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_vlans", "device": 10, "vlans": [{"id": 10, "name": "sales"}]}),
    );
    let out = run(&mut net, 1, "ping -c 1 192.168.20.11");
    assert!(out.contains("0 received"), "{out}");
    let out = run(&mut net, 1, "ping -c 1 192.168.10.12");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn the_vlan_table_lists_the_access_ports() {
    let mut net = lab();
    let vlans = snap(&mut net, 10)["vlans"].clone();
    let ten = vlans
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == json!(10))
        .unwrap();
    assert_eq!(ten["name"], json!("sales"));
    assert_eq!(ten["ports"], json!(["fa0/1", "fa0/3"]));
}

#[test]
fn a_vlan_number_out_of_range_is_refused() {
    let mut net = lab();
    let reply = send(
        &mut net,
        json!({"cmd": "set_vlans", "device": 10, "vlans": [{"id": 5000, "name": "x"}]}),
    );
    assert_eq!(reply["ok"], json!(false), "{reply}");
    let reply = send(
        &mut net,
        json!({"cmd": "set_switchport", "device": 10, "port": "fa0/1", "mode": "hybrid"}),
    );
    assert_eq!(reply["ok"], json!(false), "{reply}");
}

#[test]
fn the_switch_command_line_sets_vlans_and_ports() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 10, "switch", "Switch0");
    wire(&mut net, 20, (1, "eth0"), (10, "fa0/1"));
    wire(&mut net, 21, (2, "eth0"), (10, "fa0/2"));
    set_ip(&mut net, 1, "192.168.1.10", "");
    set_ip(&mut net, 2, "192.168.1.11", "");
    for line in [
        "enable",
        "configure terminal",
        "vlan 10",
        "name sales",
        "exit",
        "interface fa0/1",
        "switchport mode access",
        "switchport access vlan 10",
        "exit",
        "interface fa0/2",
        "switchport access vlan 20",
        "end",
    ] {
        run(&mut net, 10, line);
    }
    let brief = run(&mut net, 10, "show vlan brief");
    assert!(brief.contains("10   sales"), "{brief}");
    assert!(brief.contains("Fa0/1"), "{brief}");
    assert!(brief.contains("VLAN0020"), "{brief}");
    // PC0 is in VLAN 10 and PC1 in VLAN 20, so they cannot reach each other.
    let out = run(&mut net, 1, "ping -c 1 192.168.1.11");
    assert!(out.contains("0 received"), "{out}");
    let running = run(&mut net, 10, "show running-config");
    assert!(running.contains("switchport access vlan 10"), "{running}");
    assert!(running.contains("vlan 10"), "{running}");
    run(&mut net, 10, "configure terminal");
    run(&mut net, 10, "interface fa0/24");
    run(&mut net, 10, "switchport mode trunk");
    run(&mut net, 10, "switchport trunk allowed vlan 10,20");
    run(&mut net, 10, "end");
    let trunk = run(&mut net, 10, "show interfaces trunk");
    assert!(trunk.contains("Fa0/24"), "{trunk}");
    assert!(trunk.contains("10,20"), "{trunk}");
    let bad = run(&mut net, 10, "configure terminal");
    assert!(!bad.is_empty());
    run(&mut net, 10, "interface fa0/3");
    let refused = run(&mut net, 10, "switchport trunk allowed vlan 10");
    assert!(refused.contains("not a trunk"), "{refused}");
}

#[test]
fn the_router_command_line_makes_a_sub_interface() {
    let mut net = lab();
    for line in [
        "enable",
        "configure terminal",
        "interface g0/0.30",
        "encapsulation dot1q 30",
        "ip address 192.168.30.1 255.255.255.0",
        "end",
    ] {
        run(&mut net, 11, line);
    }
    let brief = run(&mut net, 11, "show ip interface brief");
    assert!(brief.contains("0/0.30"), "{brief}");
    let running = run(&mut net, 11, "show running-config");
    assert!(running.contains("encapsulation dot1q 30"), "{running}");
    let routes = run(&mut net, 11, "show ip route");
    assert!(
        routes.contains("192.168.30.0/24 is directly connected"),
        "{routes}"
    );
    run(&mut net, 11, "configure terminal");
    run(&mut net, 11, "no interface g0/0.30");
    run(&mut net, 11, "end");
    let after = run(&mut net, 11, "show ip interface brief");
    assert!(!after.contains("0/0.30"), "{after}");
    // The other sub-interfaces are untouched.
    let out = run(&mut net, 1, "ping -c 1 192.168.20.11");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn a_sub_interface_without_encapsulation_is_down() {
    let mut net = lab();
    run(&mut net, 11, "enable");
    run(&mut net, 11, "configure terminal");
    run(&mut net, 11, "interface g0/0.40");
    run(&mut net, 11, "ip address 192.168.40.1 255.255.255.0");
    run(&mut net, 11, "end");
    let routes = run(&mut net, 11, "show ip route");
    assert!(!routes.contains("192.168.40.0"), "{routes}");
}

#[test]
fn existing_switches_work_as_before() {
    // No VLAN settings: all ports are in VLAN 1 and frames carry no tag.
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 10, "switch", "Switch0");
    wire(&mut net, 20, (1, "eth0"), (10, "fa0/1"));
    wire(&mut net, 21, (2, "eth0"), (10, "fa0/2"));
    set_ip(&mut net, 1, "192.168.1.10", "");
    set_ip(&mut net, 2, "192.168.1.11", "");
    let out = run(&mut net, 1, "ping -c 1 192.168.1.11");
    assert!(out.contains("1 received"), "{out}");
}
