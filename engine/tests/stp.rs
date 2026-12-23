//! Spanning tree: one root, one tree, and a blocked port in a loop.

use hopwise_engine::Network;
use serde_json::{Value, json};

const SECOND: u64 = 1_000_000;

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply: Value = serde_json::from_str(&net.apply_json(&value.to_string())).unwrap();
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

fn stp(net: &mut Network, device: u32, enabled: bool, priority: u32) {
    cmd(
        net,
        json!({"cmd": "set_stp", "device": device, "enabled": enabled, "priority": priority}),
    );
}

/// PC0 (1) on S1 (10), PC1 (2) on S3 (12), and S1, S2 (11), S3 joined in a triangle.
/// S1-S2 is link 30, S2-S3 is link 31, S1-S3 is link 32.
fn triangle() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    for (id, name) in [(10, "S1"), (11, "S2"), (12, "S3")] {
        add(&mut net, id, "switch", name);
    }
    wire(&mut net, 20, (1, "eth0"), (10, "fa0/1"));
    wire(&mut net, 21, (2, "eth0"), (12, "fa0/1"));
    wire(&mut net, 30, (10, "fa0/2"), (11, "fa0/2"));
    wire(&mut net, 31, (11, "fa0/3"), (12, "fa0/3"));
    wire(&mut net, 32, (10, "fa0/3"), (12, "fa0/2"));
    for (id, ip) in [(1, "192.168.1.10"), (2, "192.168.1.11")] {
        cmd(
            &mut net,
            json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}),
        );
    }
    net
}

fn converge(net: &mut Network) {
    for id in [10, 11, 12] {
        stp(net, id, true, 32768);
    }
    net.run_for(30 * SECOND);
}

fn blocked(net: &mut Network) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for id in [10, 11, 12] {
        for p in snap(net, id)["stp"]["ports"].as_array().unwrap() {
            if p["state"] == "blocking" {
                out.push((id, p["port"].as_str().unwrap().to_string()));
            }
        }
    }
    out
}

#[test]
fn a_loop_keeps_exactly_one_port_blocked() {
    let mut net = triangle();
    converge(&mut net);
    let b = blocked(&mut net);
    assert_eq!(b.len(), 1, "{b:?}");
}

#[test]
fn the_switch_with_the_lowest_id_is_the_root() {
    let mut net = triangle();
    converge(&mut net);
    // S1 has the lowest MAC address, and the same priority.
    let s1 = snap(&mut net, 10)["stp"].clone();
    assert_eq!(s1["is_root"], json!(true), "{s1}");
    let s2 = snap(&mut net, 11)["stp"].clone();
    assert_eq!(s2["is_root"], json!(false));
    assert_eq!(s2["root_id"], s1["bridge_id"]);
    assert_eq!(s2["root_cost"], json!(19));
}

#[test]
fn a_lower_priority_wins_the_election() {
    let mut net = triangle();
    for id in [10, 11, 12] {
        stp(&mut net, id, true, if id == 12 { 4096 } else { 32768 });
    }
    net.run_for(30 * SECOND);
    assert_eq!(snap(&mut net, 12)["stp"]["is_root"], json!(true));
    assert_eq!(snap(&mut net, 10)["stp"]["is_root"], json!(false));
}

#[test]
fn hosts_reach_each_other_without_a_storm() {
    let mut net = triangle();
    converge(&mut net);
    let out = run(&mut net, 1, "ping -c 2 192.168.1.11");
    assert!(out.contains("2 received"), "{out}");
}

#[test]
fn without_spanning_tree_the_loop_is_not_broken() {
    let mut net = triangle();
    let out = run(&mut net, 1, "ping -c 1 192.168.1.11");
    // The frame circles until the hop guard ends it, and the notice says so.
    assert!(!out.is_empty());
}

#[test]
fn losing_a_cable_opens_the_blocked_port() {
    let mut net = triangle();
    converge(&mut net);
    let before = blocked(&mut net);
    assert_eq!(before.len(), 1);
    // Cut the cable of a forwarding path.
    cmd(&mut net, json!({"cmd": "disconnect", "link": 30}));
    net.run_for(40 * SECOND);
    assert!(blocked(&mut net).is_empty(), "{:?}", blocked(&mut net));
    let out = run(&mut net, 1, "ping -c 1 192.168.1.11");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn a_port_goes_through_listening_and_learning() {
    let mut net = triangle();
    for id in [10, 11, 12] {
        stp(&mut net, id, true, 32768);
    }
    net.run_for(3 * SECOND);
    let states: Vec<String> = snap(&mut net, 10)["stp"]["ports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["state"].as_str().unwrap().to_string())
        .collect();
    assert!(states.iter().all(|s| s != "forwarding"), "{states:?}");
    net.run_for(30 * SECOND);
    let states: Vec<String> = snap(&mut net, 10)["stp"]["ports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["state"].as_str().unwrap().to_string())
        .collect();
    assert!(
        states.iter().all(|s| s == "forwarding"),
        "the root forwards on all ports: {states:?}"
    );
}

#[test]
fn the_command_line_turns_it_on_and_shows_the_tree() {
    let mut net = triangle();
    for id in [11, 12] {
        stp(&mut net, id, true, 32768);
    }
    for line in [
        "enable",
        "configure terminal",
        "spanning-tree",
        "spanning-tree priority 4096",
        "end",
    ] {
        run(&mut net, 10, line);
    }
    net.run_for(30 * SECOND);
    let show = run(&mut net, 10, "show spanning-tree");
    assert!(show.contains("This bridge is the root"), "{show}");
    assert!(show.contains("FWD"), "{show}");
    let running = run(&mut net, 10, "show running-config");
    assert!(running.contains("spanning-tree priority 4096"), "{running}");
    run(&mut net, 10, "configure terminal");
    let bad = run(&mut net, 10, "spanning-tree priority 100");
    assert!(bad.contains("multiple of 4096"), "{bad}");
}

#[test]
fn a_priority_that_is_not_a_multiple_of_4096_is_refused() {
    let mut net = triangle();
    let reply: Value = serde_json::from_str(&net.apply_json(
        &json!({"cmd": "set_stp", "device": 10, "enabled": true, "priority": 100}).to_string(),
    ))
    .unwrap();
    assert_eq!(reply["ok"], json!(false), "{reply}");
}

#[test]
fn bpdus_are_frames_on_the_cable() {
    let mut net = triangle();
    stp(&mut net, 10, true, 32768);
    let update = net.run_for(3 * SECOND);
    let events = serde_json::to_value(&update.events).unwrap();
    assert!(
        events
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "transit" && e["proto"] == "stp"),
        "{events}"
    );
}

#[test]
fn turning_it_off_forwards_everywhere_again() {
    let mut net = triangle();
    converge(&mut net);
    for id in [10, 11, 12] {
        stp(&mut net, id, false, 32768);
    }
    assert!(blocked(&mut net).is_empty());
}
