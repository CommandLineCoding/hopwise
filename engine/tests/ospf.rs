//! OSPF in one area: neighbours, the database, shortest paths, and failover.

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
        json!({"cmd": "add_device", "id": id, "kind": "router", "name": name, "ports": 4}),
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

fn ospf(net: &mut Network, device: u32, enabled: bool) -> Value {
    let reply: Value = serde_json::from_str(
        &net.apply_json(
            &json!({"cmd": "set_ospf", "device": device, "enabled": enabled, "process": 1,
                "networks": [{"network": "10.0.0.0", "wildcard": "0.255.255.255"},
                             {"network": "192.168.0.0", "wildcard": "0.0.255.255"}]})
            .to_string(),
        ),
    )
    .unwrap();
    reply
}

fn snapshot(net: &mut Network, device: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
}

fn ping(net: &mut Network, device: u32, target: &str) -> String {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": format!("ping -c 1 {target}")}),
    );
    net.run_until_idle()
        .terminal
        .iter()
        .filter(|t| t.device == device)
        .map(|t| t.text.clone())
        .collect()
}

/// The O routes of a router as (network, cost, next hop).
fn ospf_routes(net: &mut Network, device: u32) -> Vec<(String, u64, String)> {
    snapshot(net, device)["routes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["type"] == "O")
        .map(|r| {
            (
                r["network"].as_str().unwrap().to_string(),
                r["cost"].as_u64().unwrap(),
                r["next_hop"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// A triangle of routers. PC0 (1) is on R1 (3), PC1 (2) on R3 (5), PC2 (6) on R2 (4).
/// R1-R2 is link 10, R2-R3 is link 11, R1-R3 is link 12. OSPF is off.
fn triangle() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.3.10", "192.168.3.1");
    pc(&mut net, 6, "PC2", "192.168.2.10", "192.168.2.1");
    router(
        &mut net,
        3,
        "R1",
        &[
            ("g0/0", "192.168.1.1", "255.255.255.0"),
            ("g0/1", "10.0.12.1", "255.255.255.252"),
            ("g0/2", "10.0.13.1", "255.255.255.252"),
        ],
    );
    router(
        &mut net,
        4,
        "R2",
        &[
            ("g0/0", "192.168.2.1", "255.255.255.0"),
            ("g0/1", "10.0.12.2", "255.255.255.252"),
            ("g0/2", "10.0.23.1", "255.255.255.252"),
        ],
    );
    router(
        &mut net,
        5,
        "R3",
        &[
            ("g0/0", "192.168.3.1", "255.255.255.0"),
            ("g0/1", "10.0.23.2", "255.255.255.252"),
            ("g0/2", "10.0.13.2", "255.255.255.252"),
        ],
    );
    wire(&mut net, 7, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 8, (6, "eth0"), (4, "g0/0"));
    wire(&mut net, 9, (2, "eth0"), (5, "g0/0"));
    wire(&mut net, 10, (3, "g0/1"), (4, "g0/1"));
    wire(&mut net, 11, (4, "g0/2"), (5, "g0/1"));
    wire(&mut net, 12, (3, "g0/2"), (5, "g0/2"));
    net
}

fn converged() -> Network {
    let mut net = triangle();
    for r in [3, 4, 5] {
        assert_eq!(ospf(&mut net, r, true)["ok"], json!(true));
    }
    net.run_until_idle();
    net
}

#[test]
fn routers_become_neighbours_and_share_one_database() {
    let mut net = converged();
    for r in [3, 4, 5] {
        let view = snapshot(&mut net, r)["ospf"].clone();
        assert_eq!(view["enabled"], json!(true));
        assert_eq!(view["neighbors"].as_array().unwrap().len(), 2, "{view}");
        assert!(
            view["neighbors"]
                .as_array()
                .unwrap()
                .iter()
                .all(|n| n["state"] == "FULL"),
            "{view}"
        );
        assert_eq!(view["database"].as_array().unwrap().len(), 3, "{view}");
    }
}

#[test]
fn the_router_id_is_the_highest_address() {
    let mut net = converged();
    assert_eq!(
        snapshot(&mut net, 3)["ospf"]["router_id"],
        json!("192.168.1.1")
    );
    assert_eq!(
        snapshot(&mut net, 4)["ospf"]["router_id"],
        json!("192.168.2.1")
    );
}

#[test]
fn routes_are_marked_o_and_take_the_shortest_path() {
    let mut net = converged();
    let routes = ospf_routes(&mut net, 3);
    let find = |n: &str| {
        routes
            .iter()
            .find(|r| r.0 == n)
            .unwrap_or_else(|| panic!("{routes:?}"))
    };
    // R3 is one link away, so its LAN costs the link and the stub: 2.
    assert_eq!(find("192.168.3.0/24").1, 2);
    assert_eq!(find("192.168.3.0/24").2, "10.0.13.2");
    assert_eq!(find("192.168.2.0/24").1, 2);
    assert_eq!(find("192.168.2.0/24").2, "10.0.12.2");
    // 10.0.23.0/30 is between R2 and R3, two links from R1's point of view.
    assert_eq!(find("10.0.23.0/30").1, 2);
}

#[test]
fn ping_works_across_the_area() {
    let mut net = converged();
    let out = ping(&mut net, 1, "192.168.3.10");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn losing_the_short_path_moves_traffic_to_the_long_one() {
    let mut net = converged();
    cmd(&mut net, json!({"cmd": "disconnect", "link": 12}));
    net.run_until_idle();
    let routes = ospf_routes(&mut net, 3);
    let r = routes.iter().find(|r| r.0 == "192.168.3.0/24").unwrap();
    // Through R2 now: link to R2, link to R3 and the LAN.
    assert_eq!(r.1, 3, "{routes:?}");
    assert_eq!(r.2, "10.0.12.2");
    let out = ping(&mut net, 1, "192.168.3.10");
    assert!(out.contains("1 sent, 1 received"), "{out}");
    assert_eq!(
        snapshot(&mut net, 3)["ospf"]["neighbors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_silent_neighbour_is_dropped_after_forty_seconds() {
    let mut net = converged();
    // Turning OSPF off on R2 stops its hellos without any link going down.
    ospf(&mut net, 4, false);
    net.run_for(30 * SECOND);
    assert_eq!(
        snapshot(&mut net, 3)["ospf"]["neighbors"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    net.run_for(20 * SECOND);
    net.run_until_idle();
    let n = snapshot(&mut net, 3)["ospf"]["neighbors"].clone();
    assert_eq!(n.as_array().unwrap().len(), 1, "{n}");
    // The LAN of R2 is reached no more.
    let routes = ospf_routes(&mut net, 3);
    assert!(routes.iter().all(|r| r.0 != "192.168.2.0/24"), "{routes:?}");
}

#[test]
fn a_router_that_comes_back_learns_the_database_again() {
    let mut net = converged();
    ospf(&mut net, 4, false);
    net.run_for(60 * SECOND);
    ospf(&mut net, 4, true);
    net.run_until_idle();
    let routes = ospf_routes(&mut net, 3);
    assert!(routes.iter().any(|r| r.0 == "192.168.2.0/24"), "{routes:?}");
    assert_eq!(
        snapshot(&mut net, 4)["ospf"]["database"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn ospf_wins_over_rip_for_the_same_network() {
    let mut net = converged();
    for r in [3, 4, 5] {
        cmd(
            &mut net,
            json!({"cmd": "set_rip", "device": r, "enabled": true, "networks": ["192.168.1.0", "192.168.2.0", "192.168.3.0", "10.0.0.0"]}),
        );
    }
    net.run_for(70 * SECOND);
    let snap = snapshot(&mut net, 3);
    let kinds: Vec<&str> = snap["routes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["network"] == "192.168.3.0/24")
        .map(|r| r["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["O"]);
}

#[test]
fn the_wildcard_has_to_be_a_wildcard() {
    let mut net = triangle();
    let reply: Value = serde_json::from_str(
        &net.apply_json(
            &json!({"cmd": "set_ospf", "device": 3, "enabled": true, "process": 1,
                "networks": [{"network": "10.0.0.0", "wildcard": "255.0.0.0"}]})
            .to_string(),
        ),
    )
    .unwrap();
    assert_eq!(reply["ok"], json!(false), "{reply}");
}

#[test]
fn a_network_statement_decides_which_ports_take_part() {
    let mut net = triangle();
    // Only the link between R1 and R2 is covered on both sides.
    for r in [3, 4] {
        cmd(
            &mut net,
            json!({"cmd": "set_ospf", "device": r, "enabled": true, "process": 1,
                   "networks": [{"network": "10.0.12.0", "wildcard": "0.0.0.3"}]}),
        );
    }
    net.run_until_idle();
    let n = snapshot(&mut net, 3)["ospf"]["neighbors"].clone();
    assert_eq!(n.as_array().unwrap().len(), 1, "{n}");
    assert_eq!(n[0]["port"], json!("g0/1"));
}

#[test]
fn the_command_line_configures_and_shows_ospf() {
    let mut net = triangle();
    let run = |net: &mut Network, line: &str| -> String {
        cmd(net, json!({"cmd": "terminal", "device": 3, "line": line}));
        net.run_until_idle()
            .terminal
            .iter()
            .filter(|t| t.device == 3)
            .map(|t| t.text.clone())
            .collect()
    };
    for r in [4, 5] {
        ospf(&mut net, r, true);
    }
    for line in [
        "enable",
        "configure terminal",
        "router ospf 1",
        "network 10.0.0.0 0.255.255.255 area 0",
        "network 192.168.0.0 0.0.255.255 area 0",
        "end",
    ] {
        run(&mut net, line);
    }
    let neighbours = run(&mut net, "show ip ospf neighbor");
    assert!(neighbours.contains("FULL/  -"), "{neighbours}");
    assert!(
        neighbours.contains("g0/1") || neighbours.contains("GigabitEthernet0/1"),
        "{neighbours}"
    );
    let route = run(&mut net, "show ip route");
    assert!(route.contains("O - OSPF"), "{route}");
    assert!(route.contains("[110/2] via"), "{route}");
    assert!(!route.contains("R    "), "{route}");
    let database = run(&mut net, "show ip ospf database");
    assert!(database.contains("192.168.2.1"), "{database}");
    let overview = run(&mut net, "show ip ospf");
    assert!(overview.contains("ospf 1"), "{overview}");
    assert!(
        overview.contains("Adjacent neighbor count is 2"),
        "{overview}"
    );
    let running = run(&mut net, "show running-config");
    assert!(running.contains("router ospf 1"), "{running}");
    assert!(
        running.contains(" network 10.0.0.0 0.255.255.255 area 0"),
        "{running}"
    );
    let wrong = run(&mut net, "configure terminal");
    assert!(!wrong.is_empty());
    let bad = {
        run(&mut net, "router ospf 1");
        run(&mut net, "network 10.0.0.0 0.255.255.255 area 5")
    };
    assert!(bad.contains("area 0 only"), "{bad}");
}

#[test]
fn the_exchange_is_hellos_and_updates() {
    let mut net = triangle();
    ospf(&mut net, 3, true);
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let hello = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit")
        .any(|e| {
            e["summary"]
                .as_str()
                .is_some_and(|s| s.starts_with("OSPF hello"))
        });
    assert!(hello, "{events}");
}

/// The triangle, but the direct cable between R1 and R3 is a serial line. R1-R2 is link 10, R2-R3 is link 11.
fn serial_shortcut() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.3.10", "192.168.3.1");
    for (id, name) in [(3, "R1"), (4, "R2"), (5, "R3")] {
        cmd(
            &mut net,
            json!({"cmd": "add_device", "id": id, "kind": "router", "name": name, "ports": 3, "serial": 1}),
        );
    }
    let set = |net: &mut Network, id: u32, port: &str, ip: &str, mask: &str| {
        cmd(
            net,
            json!({"cmd": "set_interface", "device": id, "port": port, "ip": ip, "mask": mask, "admin_up": true}),
        );
    };
    set(&mut net, 3, "g0/0", "192.168.1.1", "255.255.255.0");
    set(&mut net, 3, "g0/1", "10.0.12.1", "255.255.255.252");
    set(&mut net, 3, "s0/0", "10.0.13.1", "255.255.255.252");
    set(&mut net, 4, "g0/1", "10.0.12.2", "255.255.255.252");
    set(&mut net, 4, "g0/2", "10.0.23.1", "255.255.255.252");
    set(&mut net, 5, "g0/0", "192.168.3.1", "255.255.255.0");
    set(&mut net, 5, "g0/1", "10.0.23.2", "255.255.255.252");
    set(&mut net, 5, "s0/0", "10.0.13.2", "255.255.255.252");
    wire(&mut net, 7, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 9, (2, "eth0"), (5, "g0/0"));
    wire(&mut net, 10, (3, "g0/1"), (4, "g0/1"));
    wire(&mut net, 11, (4, "g0/2"), (5, "g0/1"));
    wire(&mut net, 12, (3, "s0/0"), (5, "s0/0"));
    for r in [3, 4, 5] {
        assert_eq!(ospf(&mut net, r, true)["ok"], json!(true));
    }
    net.run_for(60 * SECOND);
    net
}

#[test]
fn a_serial_line_costs_more_than_two_gigabit_links_so_the_longer_path_wins() {
    let mut net = serial_shortcut();
    let routes = ospf_routes(&mut net, 3);
    let lan = routes
        .iter()
        .find(|r| r.0 == "192.168.3.0/24")
        .unwrap_or_else(|| panic!("{routes:?}"));
    // Through R2: two Gigabit links and the LAN, 1 + 1 + 1. The serial shortcut would cost 64 + 1.
    assert_eq!(lan.2, "10.0.12.2", "{routes:?}");
    assert_eq!(lan.1, 3, "{routes:?}");
}

#[test]
fn the_serial_network_itself_costs_the_speed_of_the_line() {
    let mut net = serial_shortcut();
    let routes = ospf_routes(&mut net, 4);
    let serial = routes
        .iter()
        .find(|r| r.0 == "10.0.13.0/30")
        .unwrap_or_else(|| panic!("{routes:?}"));
    // R2 reaches R1 for 1, and R1 counts 64 for its serial port.
    assert_eq!(serial.1, 65, "{routes:?}");
}

#[test]
fn when_the_faster_path_is_cut_the_serial_line_is_used() {
    let mut net = serial_shortcut();
    cmd(&mut net, json!({"cmd": "disconnect", "link": 10}));
    net.run_for(60 * SECOND);
    let routes = ospf_routes(&mut net, 3);
    let lan = routes
        .iter()
        .find(|r| r.0 == "192.168.3.0/24")
        .unwrap_or_else(|| panic!("{routes:?}"));
    assert_eq!(lan.2, "10.0.13.2", "{routes:?}");
    assert_eq!(lan.1, 65, "{routes:?}");
    assert!(ping(&mut net, 1, "192.168.3.10").contains("1 received"));
}
