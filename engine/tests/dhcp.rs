//! A server that hands out addresses, and clients that ask for them.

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

fn set_ip(net: &mut Network, id: u32, ip: &str, gateway: &str) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": gateway, "dns": ""}),
    );
}

fn use_dhcp(net: &mut Network, id: u32) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
}

fn pool(net: &mut Network, server: u32, first: &str, size: u16) -> Value {
    send(
        net,
        json!({"cmd": "set_services", "device": server, "dhcp_enabled": true, "dhcp_first": first, "dhcp_size": size}),
    )
}

fn config(net: &mut Network, id: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": id}))["snapshot"]["config"].clone()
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

/// PC0 (1) and PC1 (2) on Switch0 (3) with Server0 (4) at 192.168.1.2.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (2, "eth0"), (3, "fa0/2"));
    wire(&mut net, 3, (4, "eth0"), (3, "fa0/3"));
    set_ip(&mut net, 4, "192.168.1.2", "192.168.1.1");
    let reply = pool(&mut net, 4, "192.168.1.100", 50);
    assert_eq!(reply["ok"], json!(true), "{reply}");
    net
}

#[test]
fn a_client_gets_an_address_from_the_pool() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    net.run_until_idle();
    let cfg = config(&mut net, 1);
    assert_eq!(cfg["ip"], json!("192.168.1.100"));
    assert_eq!(cfg["mask"], json!("255.255.255.0"));
    assert_eq!(cfg["gateway"], json!("192.168.1.1"));
    assert_eq!(cfg["dhcp"], json!(true));
    assert_eq!(cfg["dhcp_state"], json!("bound"));
}

#[test]
fn the_exchange_is_discover_offer_request_acknowledgement() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let texts: Vec<String> = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit")
        .filter_map(|e| e["summary"].as_str().map(str::to_string))
        .filter(|s| s.starts_with("DHCP"))
        .collect();
    // Each message crosses two cables, and the switch repeats the first ones to the server's side too.
    assert!(
        texts.iter().any(|s| s.starts_with("DHCP discover")),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|s| s.starts_with("DHCP offer of 192.168.1.100")),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|s| s.starts_with("DHCP request for 192.168.1.100")),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|s| s.starts_with("DHCP acknowledgement of 192.168.1.100")),
        "{texts:?}"
    );
}

#[test]
fn two_clients_get_different_addresses() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    use_dhcp(&mut net, 2);
    net.run_until_idle();
    let a = config(&mut net, 1)["ip"].clone();
    let b = config(&mut net, 2)["ip"].clone();
    assert_ne!(a, b);
    assert_eq!(a, json!("192.168.1.100"));
    assert_eq!(b, json!("192.168.1.101"));
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 4}));
    assert_eq!(
        snap["snapshot"]["services"]["leases"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_client_that_asks_again_keeps_its_address() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    use_dhcp(&mut net, 2);
    net.run_until_idle();
    let before = config(&mut net, 2)["ip"].clone();
    // The other client leaves and asks again, so the first free address would have changed.
    let out = run(&mut net, 2, "dhclient");
    assert!(out.contains("DHCPACK of 192.168.1.101"), "{out}");
    assert!(out.contains("bound to 192.168.1.101"), "{out}");
    assert_eq!(config(&mut net, 2)["ip"], before);
}

#[test]
fn a_client_started_before_the_cable_asks_when_the_link_comes_up() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "server", "Server0");
    set_ip(&mut net, 4, "192.168.1.2", "");
    assert_eq!(pool(&mut net, 4, "192.168.1.50", 10)["ok"], json!(true));
    use_dhcp(&mut net, 1);
    assert_eq!(config(&mut net, 1)["dhcp_state"], json!("idle"));
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 3, (4, "eth0"), (3, "fa0/2"));
    net.run_until_idle();
    assert_eq!(config(&mut net, 1)["ip"], json!("192.168.1.50"));
}

#[test]
fn the_leased_address_works_for_ping() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    net.run_until_idle();
    let out = run(&mut net, 1, "ping -c 2 192.168.1.2");
    assert!(out.contains("2 sent, 2 received"), "{out}");
}

#[test]
fn a_pool_that_runs_out_leaves_the_next_client_without_an_address() {
    let mut net = lab();
    assert_eq!(pool(&mut net, 4, "192.168.1.100", 1)["ok"], json!(true));
    use_dhcp(&mut net, 1);
    net.run_until_idle();
    use_dhcp(&mut net, 2);
    net.run_until_idle();
    assert_eq!(config(&mut net, 1)["ip"], json!("192.168.1.100"));
    let cfg = config(&mut net, 2);
    assert_eq!(cfg["ip"], json!(""));
    assert_eq!(cfg["dhcp_state"], json!("failed"));
}

#[test]
fn a_client_with_no_server_gives_up() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 3, "switch", "Switch0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    use_dhcp(&mut net, 1);
    net.run_until_idle(); // returns, so the retries are finite
    assert_eq!(config(&mut net, 1)["dhcp_state"], json!("failed"));
    let out = run(&mut net, 1, "dhclient");
    assert!(out.contains("No DHCPOFFERS received."), "{out}");
}

#[test]
fn the_server_never_hands_out_its_own_address_or_the_gateway() {
    let mut net = lab();
    assert_eq!(pool(&mut net, 4, "192.168.1.1", 3)["ok"], json!(true));
    use_dhcp(&mut net, 1);
    use_dhcp(&mut net, 2);
    net.run_until_idle();
    // .1 is the gateway and .2 is the server, so the pool of .1 to .3 only has .3 to give.
    assert_eq!(config(&mut net, 1)["ip"], json!("192.168.1.3"));
    assert_eq!(config(&mut net, 2)["dhcp_state"], json!("failed"));
}

#[test]
fn dhcp_does_not_cross_a_router() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "router", "R1");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (2, "g0/0"));
    wire(&mut net, 2, (2, "g0/1"), (3, "fa0/1"));
    wire(&mut net, 3, (4, "eth0"), (3, "fa0/2"));
    set_ip(&mut net, 4, "192.168.2.2", "192.168.2.1");
    assert_eq!(pool(&mut net, 4, "192.168.2.100", 10)["ok"], json!(true));
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/0", "ip": "192.168.1.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/1", "ip": "192.168.2.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    use_dhcp(&mut net, 1);
    net.run_until_idle();
    assert_eq!(config(&mut net, 1)["dhcp_state"], json!("failed"));
}

#[test]
fn a_typed_address_ends_dhcp() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    net.run_until_idle();
    run(&mut net, 1, "ip addr add 192.168.1.60/24 dev eth0");
    let cfg = config(&mut net, 1);
    assert_eq!(cfg["dhcp"], json!(false));
    assert_eq!(cfg["ip"], json!("192.168.1.60"));
}

#[test]
fn switching_back_to_static_uses_the_typed_values() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    net.run_until_idle();
    set_ip(&mut net, 1, "192.168.1.9", "");
    net.run_until_idle();
    let cfg = config(&mut net, 1);
    assert_eq!(cfg["dhcp"], json!(false));
    assert_eq!(cfg["ip"], json!("192.168.1.9"));
}

#[test]
fn a_pool_has_to_fit_the_servers_network() {
    let mut net = lab();
    let outside = pool(&mut net, 4, "192.168.2.100", 10);
    assert_eq!(outside["ok"], json!(false));
    let too_big = pool(&mut net, 4, "192.168.1.200", 100);
    assert_eq!(too_big["ok"], json!(false), "{too_big}");
    let zero = pool(&mut net, 4, "192.168.1.100", 0);
    assert_eq!(zero["ok"], json!(false));
    let no_address = {
        let mut n = Network::new();
        add(&mut n, 4, "server", "Server0");
        pool(&mut n, 4, "192.168.1.100", 10)
    };
    assert_eq!(no_address["ok"], json!(false));
    assert!(no_address["error"].as_str().unwrap().contains("address"));
}

#[test]
fn only_a_server_has_services() {
    let mut net = lab();
    let reply = pool(&mut net, 1, "192.168.1.100", 10);
    assert_eq!(reply["ok"], json!(false));
}

#[test]
fn a_server_that_is_not_serving_ignores_discovers() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 4, "dhcp_enabled": false, "dhcp_first": "192.168.1.100", "dhcp_size": 50}),
    );
    use_dhcp(&mut net, 1);
    net.run_until_idle();
    assert_eq!(config(&mut net, 1)["dhcp_state"], json!("failed"));
}

#[test]
fn shrinking_the_pool_keeps_the_leases_that_still_fit() {
    let mut net = lab();
    use_dhcp(&mut net, 1);
    use_dhcp(&mut net, 2);
    net.run_until_idle();
    assert_eq!(pool(&mut net, 4, "192.168.1.100", 1)["ok"], json!(true));
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 4}));
    let leases = snap["snapshot"]["services"]["leases"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(leases, 1);
    // The client that lost its lease asks again and finds the pool full.
    use_dhcp(&mut net, 2);
    net.run_until_idle();
    assert_eq!(config(&mut net, 2)["dhcp_state"], json!("failed"));
    assert_eq!(config(&mut net, 1)["ip"], json!("192.168.1.100"));
}
