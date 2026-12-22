//! RIP: learning routes, split horizon, timers, and the background tick.

use hopwise_engine::Network;
use serde_json::{Value, json};

const SECOND: u64 = 1_000_000;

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

fn wire(net: &mut Network, link: u32, a: (u32, &str), b: (u32, &str)) {
    cmd(
        net,
        json!({
            "cmd": "connect", "link": link, "cable": "auto",
            "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}
        }),
    );
}

fn rip(net: &mut Network, device: u32, enabled: bool, networks: &[&str]) {
    cmd(
        net,
        json!({"cmd": "set_rip", "device": device, "enabled": enabled, "networks": networks}),
    );
}

fn snapshot(net: &mut Network, device: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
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

/// The R routes of a router as (network, cost, next hop).
fn rip_routes(net: &mut Network, device: u32) -> Vec<(String, u64, String)> {
    snapshot(net, device)["routes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["type"] == "R")
        .map(|r| {
            (
                r["network"].as_str().unwrap().to_string(),
                r["cost"].as_u64().unwrap(),
                r["next_hop"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// PC0 (1) - R1 (3) - R2 (4) - R3 (5) - PC1 (2). RIP is off.
fn chain() -> Network {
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
            ("g0/1", "10.0.1.1", "255.255.255.252"),
        ],
    );
    router(
        &mut net,
        5,
        "R3",
        &[
            ("g0/0", "10.0.1.2", "255.255.255.252"),
            ("g0/1", "192.168.3.1", "255.255.255.0"),
        ],
    );
    wire(&mut net, 1, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 2, (3, "g0/1"), (4, "g0/0"));
    wire(&mut net, 3, (4, "g0/1"), (5, "g0/0"));
    wire(&mut net, 4, (5, "g0/1"), (2, "eth0"));
    net
}

fn chain_with_rip() -> Network {
    let mut net = chain();
    rip(&mut net, 3, true, &["192.168.1.0", "10.0.0.0"]);
    rip(&mut net, 4, true, &["10.0.0.0"]);
    rip(&mut net, 5, true, &["10.0.0.0", "192.168.3.0"]);
    net.run_until_idle();
    net
}

#[test]
fn the_simulation_goes_idle_with_rip_running() {
    let mut net = chain();
    rip(&mut net, 3, true, &["192.168.1.0", "10.0.0.0"]);
    let update = net.run_until_idle();
    assert!(!update.busy, "RIP's tick must not keep the simulation busy");
}

#[test]
fn three_routers_learn_each_others_networks_at_once() {
    let mut net = chain_with_rip();
    let r1 = rip_routes(&mut net, 3);
    assert!(
        r1.contains(&("192.168.3.0/24".to_string(), 2, "10.0.0.2".to_string())),
        "{r1:?}"
    );
    assert!(
        r1.contains(&("10.0.1.0/30".to_string(), 1, "10.0.0.2".to_string())),
        "{r1:?}"
    );
    let r3 = rip_routes(&mut net, 5);
    assert!(
        r3.contains(&("192.168.1.0/24".to_string(), 2, "10.0.1.1".to_string())),
        "{r3:?}"
    );
}

#[test]
fn a_ping_crosses_three_routers_with_ttl_61() {
    let mut net = chain_with_rip();
    let out = ping(&mut net, 1, "192.168.3.10");
    assert!(out.contains("1 received"), "got: {out}");
    assert!(out.contains("ttl=61"), "got: {out}");
}

#[test]
fn a_router_does_not_announce_a_route_back_out_of_the_port_it_came_from() {
    let mut net = chain();
    rip(&mut net, 3, true, &["192.168.1.0", "10.0.0.0"]);
    net.run_until_idle();
    rip(&mut net, 4, true, &["10.0.0.0"]);
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    // R2 sent responses to R1 (device 3). None may list 10.0.0.0, the network they share,
    // or 192.168.1.0, which R2 learned from R1.
    let mut checked = 0;
    for e in events.as_array().unwrap() {
        if e["type"] == "transit" && e["from_device"] == 4 && e["to_device"] == 3 {
            if let Some(entries) = e["frame"]["rip"]["entries"].as_array() {
                checked += 1;
                for entry in entries {
                    assert_ne!(entry["network"], "10.0.0.0", "{e}");
                    assert_ne!(entry["network"], "192.168.1.0", "{e}");
                }
            }
        }
    }
    assert!(checked >= 1, "R2 never sent R1 a response");
}

#[test]
fn a_static_route_wins_over_a_rip_route_for_the_same_network() {
    let mut net = chain_with_rip();
    cmd(
        &mut net,
        json!({"cmd": "add_static_route", "device": 3, "network": "192.168.3.0", "mask": "255.255.255.0", "next_hop": "10.0.0.2"}),
    );
    let routes = snapshot(&mut net, 3)["routes"].clone();
    let for_lan: Vec<&Value> = routes
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["network"] == "192.168.3.0/24")
        .collect();
    assert_eq!(for_lan.len(), 1, "one route per network: {routes}");
    assert_eq!(for_lan[0]["type"], "S");
}

#[test]
fn a_link_that_goes_down_takes_the_route_away_at_once() {
    let mut net = chain_with_rip();
    cmd(&mut net, json!({"cmd": "disconnect", "link": 3}));
    net.run_until_idle();
    let r1 = rip_routes(&mut net, 3);
    assert!(
        !r1.iter().any(|(n, _, _)| n == "192.168.3.0/24"),
        "R1 still has the route: {r1:?}"
    );
    let out = ping(&mut net, 1, "192.168.3.10");
    assert!(out.contains("0 received"), "got: {out}");
}

#[test]
fn a_silent_neighbour_is_forgotten_after_180_seconds() {
    let mut net = chain_with_rip();
    // R3 stops speaking RIP, but nothing tells the others.
    rip(&mut net, 5, false, &[]);
    net.run_for(100 * SECOND);
    let r1 = rip_routes(&mut net, 3);
    assert!(
        r1.iter().any(|(n, _, _)| n == "192.168.3.0/24"),
        "the route should still be there at 100 s: {r1:?}"
    );
    net.run_for(100 * SECOND);
    let r1 = rip_routes(&mut net, 3);
    assert!(
        !r1.iter().any(|(n, _, _)| n == "192.168.3.0/24"),
        "the route should be gone at 200 s: {r1:?}"
    );
}

#[test]
fn updates_go_out_every_30_seconds() {
    let mut net = chain_with_rip();
    net.run_until_idle();
    let update = net.run_for(31 * SECOND);
    let events = serde_json::to_value(&update.events).unwrap();
    let responses = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["frame"]["rip"]["command"] == "2 (response)")
        .count();
    assert!(
        responses >= 3,
        "expected a regular update from each router, saw {responses}"
    );
}

#[test]
fn the_clock_runs_at_real_speed_when_only_rip_is_waiting() {
    let mut net = chain_with_rip();
    let before = net.now();
    // One real second of waiting. The next RIP tick is a second away, and nothing else is waiting.
    net.advance(SECOND as f64, 500.0);
    let moved = net.now() - before;
    assert!(
        (900_000..=1_100_000).contains(&moved),
        "the clock moved {moved} microseconds"
    );
}

#[test]
fn stepping_with_only_rip_waiting_reaches_the_next_update() {
    let mut net = chain_with_rip();
    cmd(&mut net, json!({"cmd": "record", "on": true}));
    let before = net.now();
    let stepped = cmd(&mut net, json!({"cmd": "step"}));
    assert_eq!(stepped["stepped"], true);
    assert!(
        net.now() > before + 5 * SECOND,
        "Next should run on to the regular update"
    );
}

#[test]
fn rip_off_clears_the_learned_routes() {
    let mut net = chain_with_rip();
    rip(&mut net, 3, false, &[]);
    assert!(rip_routes(&mut net, 3).is_empty());
    assert_eq!(snapshot(&mut net, 3)["rip"]["enabled"], false);
}

#[test]
fn network_statements_are_classful() {
    let mut net = chain();
    rip(&mut net, 3, true, &["192.168.1.77", "10.99.1.1"]);
    let nets = snapshot(&mut net, 3)["rip"]["networks"].clone();
    assert_eq!(nets, json!(["10.0.0.0", "192.168.1.0"]));
}
