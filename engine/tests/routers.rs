//! Routers: forwarding, static routes and the ICMP errors they send.

use hopwise_engine::Network;
use serde_json::{Value, json};

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply: Value = serde_json::from_str(&net.apply_json(&value.to_string())).unwrap();
    assert_eq!(reply["ok"], json!(true), "command failed: {reply}");
    reply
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

fn router(net: &mut Network, id: u32, name: &str, ifaces: &[(&str, &str, &str)]) {
    cmd(
        net,
        json!({"cmd": "add_device", "id": id, "kind": "router", "name": name}),
    );
    for (port, ip, mask) in ifaces {
        cmd(
            net,
            json!({"cmd": "set_interface", "device": id, "port": port, "ip": ip, "mask": mask, "admin_up": true}),
        );
    }
}

fn wire(net: &mut Network, link: u32, a: (u32, &str), b: (u32, &str)) -> Value {
    cmd(
        net,
        json!({
            "cmd": "connect", "link": link, "cable": "auto",
            "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}
        }),
    )
}

fn route(net: &mut Network, device: u32, network: &str, mask: &str, via: &str) {
    cmd(
        net,
        json!({"cmd": "add_static_route", "device": device, "network": network, "mask": mask, "next_hop": via}),
    );
}

fn ping(net: &mut Network, device: u32, target: &str) -> String {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": format!("ping -c 1 {target}")}),
    );
    let update = net.run_until_idle();
    update
        .terminal
        .iter()
        .filter(|t| t.device == device)
        .map(|t| t.text.clone())
        .collect()
}

fn snapshot(net: &mut Network, device: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
}

/// PC0 (id 1) behind R1 (id 3) behind PC1 (id 2): two LANs, one router.
fn one_router() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.2.10", "192.168.2.1");
    router(
        &mut net,
        3,
        "R1",
        &[
            ("g0/0", "192.168.1.1", "255.255.255.0"),
            ("g0/1", "192.168.2.1", "255.255.255.0"),
        ],
    );
    wire(&mut net, 1, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 2, (2, "eth0"), (3, "g0/1"));
    net
}

/// PC0 (1) - R1 (3) - R2 (4) - PC1 (2), with a /30 between the routers.
fn two_routers() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.3.10", "192.168.3.1");
    router(
        &mut net,
        3,
        "R1",
        &[
            ("g0/0", "192.168.1.1", "255.255.255.0"),
            ("g0/1", "10.0.0.1", "255.255.255.252"),
        ],
    );
    router(
        &mut net,
        4,
        "R2",
        &[
            ("g0/0", "10.0.0.2", "255.255.255.252"),
            ("g0/1", "192.168.3.1", "255.255.255.0"),
        ],
    );
    wire(&mut net, 1, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 2, (3, "g0/1"), (4, "g0/0"));
    wire(&mut net, 3, (4, "g0/1"), (2, "eth0"));
    net
}

#[test]
fn a_ping_across_one_router_comes_back_with_ttl_63() {
    let mut net = one_router();
    let out = ping(&mut net, 1, "192.168.2.10");
    assert!(out.contains("1 received"), "got: {out}");
    assert!(out.contains("ttl=63"), "got: {out}");
}

#[test]
fn a_router_answers_a_ping_to_its_own_address_with_ttl_255() {
    let mut net = one_router();
    let out = ping(&mut net, 1, "192.168.1.1");
    assert!(out.contains("1 received"), "got: {out}");
    assert!(out.contains("ttl=255"), "got: {out}");
}

#[test]
fn a_cable_from_a_pc_to_a_router_is_cross_over() {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "", "");
    router(&mut net, 2, "R1", &[]);
    let reply = wire(&mut net, 1, (1, "eth0"), (2, "g0/0"));
    assert_eq!(reply["cable"], "cross");
}

#[test]
fn no_route_gives_net_unreachable_from_the_router() {
    let mut net = two_routers();
    // R1 has no route to 192.168.3.0/24 yet.
    let out = ping(&mut net, 1, "192.168.3.10");
    assert!(
        out.contains("From 192.168.1.1: seq=1 Destination Net Unreachable"),
        "got: {out}"
    );
    assert!(out.contains("0 received"), "got: {out}");
}

#[test]
fn a_pdu_that_gets_net_unreachable_fails() {
    let mut net = two_routers();
    cmd(&mut net, json!({"cmd": "send_pdu", "src": 1, "dst": 2}));
    let update = net.run_until_idle();
    let pdus = update.pdus.expect("pdus changed");
    assert_eq!(pdus[0].status, hopwise_engine::event::PduStatus::Failed);
}

#[test]
fn two_routers_with_static_routes_carry_a_ping_with_ttl_62() {
    let mut net = two_routers();
    route(&mut net, 3, "192.168.3.0", "255.255.255.0", "10.0.0.2");
    route(&mut net, 4, "192.168.1.0", "255.255.255.0", "10.0.0.1");
    let out = ping(&mut net, 1, "192.168.3.10");
    assert!(out.contains("1 received"), "got: {out}");
    assert!(out.contains("ttl=62"), "got: {out}");
    let routes = snapshot(&mut net, 3)["routes"].clone();
    let kinds: Vec<&str> = routes
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["C", "C", "S"]);
}

#[test]
fn a_static_route_with_an_unreachable_next_hop_is_not_in_the_table() {
    let mut net = two_routers();
    route(&mut net, 3, "172.16.0.0", "255.255.0.0", "10.9.9.9");
    let snap = snapshot(&mut net, 3);
    assert_eq!(snap["static_routes"][0]["active"], false);
    assert_eq!(snap["routes"].as_array().unwrap().len(), 2);
}

#[test]
fn an_arp_broadcast_does_not_cross_a_router() {
    let mut net = one_router();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.2.10"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let pc0_mac = "0001.4A00.0001";
    for e in events.as_array().unwrap() {
        if e["type"] == "transit" && e["to_device"] == 2 {
            let arp = &e["frame"]["arp"];
            assert!(
                arp.is_null() || arp["sender_mac"] != pc0_mac,
                "PC0's ARP crossed the router: {e}"
            );
        }
    }
}

#[test]
fn the_frame_gets_a_new_header_at_each_hop() {
    let mut net = one_router();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.2.10"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let mut macs = Vec::new();
    for e in events.as_array().unwrap() {
        if e["type"] == "transit" && e["summary"].as_str().unwrap().starts_with("Echo request") {
            macs.push(e["frame"]["ethernet"]["src"].as_str().unwrap().to_string());
        }
    }
    assert_eq!(macs.len(), 2, "echo request crosses two cables");
    assert_ne!(macs[0], macs[1], "the source MAC changes at the router");
}

#[test]
fn a_loop_ends_with_time_exceeded() {
    let mut net = two_routers();
    // Each router sends everything it does not know to the other one.
    route(&mut net, 3, "0.0.0.0", "0.0.0.0", "10.0.0.2");
    route(&mut net, 4, "0.0.0.0", "0.0.0.0", "10.0.0.1");
    let out = ping(&mut net, 1, "172.16.0.1");
    assert!(
        out.contains("Time to live exceeded"),
        "expected TTL exceeded, got: {out}"
    );
}

#[test]
fn a_silent_host_on_a_connected_network_gives_host_unreachable() {
    let mut net = one_router();
    let out = ping(&mut net, 1, "192.168.2.77");
    assert!(
        out.contains("From 192.168.1.1: seq=1 Destination Host Unreachable"),
        "got: {out}"
    );
}

#[test]
fn switching_an_interface_off_takes_the_link_down() {
    let mut net = one_router();
    let out = ping(&mut net, 1, "192.168.2.10");
    assert!(out.contains("1 received"), "got: {out}");
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 3, "port": "g0/1", "ip": "192.168.2.1", "mask": "255.255.255.0", "admin_up": false}),
    );
    // The cable is fine, but the far end sees the link drop, like an unplugged cable.
    assert_eq!(snapshot(&mut net, 2)["link_up"], false);
    let out = ping(&mut net, 1, "192.168.2.10");
    assert!(out.contains("0 received"), "got: {out}");
    // Switching it on again brings the link and the route back.
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 3, "port": "g0/1", "ip": "192.168.2.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    let out = ping(&mut net, 1, "192.168.2.10");
    assert!(out.contains("1 received"), "got: {out}");
}

#[test]
fn a_router_does_not_answer_an_error_with_an_error() {
    // Send a packet through a router with no route when the packet is itself an error. The easiest
    // way to make one is the loop above: the time exceeded message heads for 192.168.1.10 and must
    // not itself raise another error on the way. If it did, the run would not end.
    let mut net = two_routers();
    route(&mut net, 3, "0.0.0.0", "0.0.0.0", "10.0.0.2");
    route(&mut net, 4, "0.0.0.0", "0.0.0.0", "10.0.0.1");
    ping(&mut net, 1, "172.16.0.1");
}

#[test]
fn the_snapshot_lists_interfaces_and_the_arp_table() {
    let mut net = one_router();
    ping(&mut net, 1, "192.168.2.10");
    let snap = snapshot(&mut net, 3);
    assert_eq!(snap["kind"], "router");
    assert_eq!(snap["interfaces"][0]["ip"], "192.168.1.1");
    assert_eq!(snap["interfaces"][0]["prefix"], 24);
    assert_eq!(snap["interfaces"][1]["link_up"], true);
    let arp: Vec<&str> = snap["arp"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ip"].as_str().unwrap())
        .collect();
    assert_eq!(arp, ["192.168.1.10", "192.168.2.10"]);
}
