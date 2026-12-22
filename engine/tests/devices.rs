//! Hubs, bridges, laptops and servers.

use hopwise_engine::Network;
use serde_json::{Value, json};

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply: Value = serde_json::from_str(&net.apply_json(&value.to_string())).unwrap();
    assert_eq!(reply["ok"], json!(true), "command failed: {reply}");
    reply
}

fn add(net: &mut Network, id: u32, kind: &str, name: &str, ip: &str) {
    cmd(
        net,
        json!({"cmd": "add_device", "id": id, "kind": kind, "name": name}),
    );
    if !ip.is_empty() {
        cmd(
            net,
            json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}),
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

fn run(net: &mut Network, device: u32, line: &str) -> String {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": line}),
    );
    let update = net.run_until_idle();
    update
        .terminal
        .iter()
        .filter(|t| t.device == device)
        .map(|t| t.text.clone())
        .collect()
}

/// Runs a command and counts the frames put on cables that lead to each device.
fn arrivals(net: &mut Network, device: u32, line: &str) -> std::collections::HashMap<u32, usize> {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": line}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let mut counts = std::collections::HashMap::new();
    for e in events.as_array().unwrap() {
        if e["type"] == "transit" {
            *counts
                .entry(e["to_device"].as_u64().unwrap() as u32)
                .or_insert(0) += 1;
        }
    }
    counts
}

fn snapshot(net: &mut Network, device: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
}

#[test]
fn a_laptop_and_a_server_behave_like_pcs() {
    let mut net = Network::new();
    add(&mut net, 1, "laptop", "Laptop0", "10.0.0.1");
    add(&mut net, 2, "server", "Server0", "10.0.0.2");
    // Both are host devices, so a straight cable between them is the wrong one.
    let reply = wire(&mut net, 1, (1, "eth0"), (2, "eth0"));
    assert_eq!(reply["cable"], "cross");
    let out = run(&mut net, 1, "ping -c 1 10.0.0.2");
    assert!(out.contains("1 received"), "got: {out}");
    assert!(out.contains("0% loss"), "got: {out}");
    let out = run(&mut net, 2, "hostname");
    assert!(out.contains("server0"), "got: {out}");
}

#[test]
fn a_hub_repeats_every_frame_to_every_other_port() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0", "192.168.1.10");
    add(&mut net, 2, "pc", "PC1", "192.168.1.11");
    add(&mut net, 3, "pc", "PC2", "192.168.1.12");
    add(&mut net, 4, "hub", "Hub0", "");
    for (link, dev, port) in [(1, 1, "port 0"), (2, 2, "port 1"), (3, 3, "port 2")] {
        let reply = wire(&mut net, link, (dev, "eth0"), (4, port));
        assert_eq!(reply["cable"], "straight");
    }
    let seen = arrivals(&mut net, 1, "ping -c 1 192.168.1.11");
    // PC2 was not part of the ping, yet the hub sent it every frame, because a hub repeats everything.
    // That is the ARP request and reply and the echo request and reply: 4 frames.
    assert_eq!(seen.get(&3), Some(&4), "frames sent to PC2: {seen:?}");
    // The hub learned nothing: there is no table to read.
    assert_eq!(snapshot(&mut net, 4)["kind"], "hub");
}

#[test]
fn a_hub_has_the_number_of_ports_it_was_made_with() {
    let mut net = Network::new();
    cmd(
        &mut net,
        json!({"cmd": "add_device", "id": 1, "kind": "hub", "name": "Hub0", "ports": 12}),
    );
    let ports = snapshot(&mut net, 1)["ports"].as_array().unwrap().len();
    assert_eq!(ports, 12);
}

#[test]
fn two_frames_at_once_collide_and_are_counted() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0", "192.168.1.10");
    add(&mut net, 2, "pc", "PC1", "192.168.1.11");
    add(&mut net, 3, "pc", "PC2", "192.168.1.12");
    add(&mut net, 4, "hub", "Hub0", "");
    for (link, dev, port) in [(1, 1, "port 0"), (2, 2, "port 1"), (3, 3, "port 2")] {
        wire(&mut net, link, (dev, "eth0"), (4, port));
    }
    // Both start at the same simulated instant, so their ARP requests reach the hub together.
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.12"}),
    );
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 2, "line": "ping -c 1 192.168.1.12"}),
    );
    net.run_until_idle();
    let collisions = snapshot(&mut net, 4)["collisions"]
        .as_array()
        .unwrap()
        .len();
    assert!(collisions >= 1, "expected a collision");
}

#[test]
fn a_bridge_keeps_local_traffic_on_its_own_side() {
    // PC0 and PC1 on hub A, PC2 on hub B, a bridge between the hubs.
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0", "192.168.1.10");
    add(&mut net, 2, "pc", "PC1", "192.168.1.11");
    add(&mut net, 3, "pc", "PC2", "192.168.1.12");
    add(&mut net, 4, "hub", "HubA", "");
    add(&mut net, 5, "hub", "HubB", "");
    add(&mut net, 6, "bridge", "Bridge0", "");
    wire(&mut net, 1, (1, "eth0"), (4, "port 0"));
    wire(&mut net, 2, (2, "eth0"), (4, "port 1"));
    wire(&mut net, 3, (3, "eth0"), (5, "port 0"));
    // Hub to bridge: a hub is a network device and so is a bridge, so Auto picks cross-over.
    assert_eq!(
        wire(&mut net, 4, (4, "port 2"), (6, "port 1"))["cable"],
        "cross"
    );
    wire(&mut net, 5, (5, "port 1"), (6, "port 2"));

    // The first ping crosses the bridge, because nothing is learned yet.
    let first = arrivals(&mut net, 1, "ping -c 1 192.168.1.12");
    assert!(first.get(&3).copied().unwrap_or(0) >= 2, "{first:?}");
    // Now the bridge knows PC0 and PC1 are on side A. Pings between them never reach hub B.
    arrivals(&mut net, 2, "ping -c 1 192.168.1.10");
    let local = arrivals(&mut net, 1, "ping -c 1 192.168.1.11");
    assert_eq!(local.get(&5), None, "hub B saw local traffic: {local:?}");
    // A ping to PC2 still crosses.
    let across = arrivals(&mut net, 1, "ping -c 1 192.168.1.12");
    assert!(across.get(&5).copied().unwrap_or(0) >= 1, "{across:?}");
    let table = snapshot(&mut net, 6)["mac_table"].as_array().unwrap().len();
    assert!(table >= 2);
}

#[test]
fn a_bridge_has_two_ports() {
    let mut net = Network::new();
    add(&mut net, 1, "bridge", "Bridge0", "");
    let ports = snapshot(&mut net, 1)["ports"].as_array().unwrap().len();
    assert_eq!(ports, 2);
}

#[test]
fn hubs_in_a_loop_do_not_run_forever() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0", "192.168.1.10");
    add(&mut net, 2, "hub", "Hub0", "");
    add(&mut net, 3, "hub", "Hub1", "");
    wire(&mut net, 1, (1, "eth0"), (2, "port 0"));
    wire(&mut net, 2, (2, "port 1"), (3, "port 0"));
    wire(&mut net, 3, (2, "port 2"), (3, "port 1"));
    run(&mut net, 1, "ping -c 1 192.168.1.99");
    // Reaching this line means the run ended.
}
