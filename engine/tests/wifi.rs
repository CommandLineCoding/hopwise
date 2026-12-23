//! Access points and laptops with a Wi-Fi radio.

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

fn laptop(net: &mut Network, id: u32, name: &str, wifi: &str) {
    cmd(
        net,
        json!({"cmd": "add_device", "id": id, "kind": "laptop", "name": name, "wifi": wifi}),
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

fn at(net: &mut Network, id: u32, x: f64, y: f64) {
    cmd(
        net,
        json!({"cmd": "set_position", "device": id, "x": x, "y": y}),
    );
}

fn ap(net: &mut Network, id: u32, ssid: &str, security: &str, pass: &str) -> Value {
    send(
        net,
        json!({"cmd": "set_access_point", "device": id, "ssid": ssid, "channel": 6, "security": security, "passphrase": pass}),
    )
}

fn join(net: &mut Network, id: u32, ssid: &str, pass: &str) {
    cmd(
        net,
        json!({"cmd": "set_wifi", "device": id, "ssid": ssid, "passphrase": pass}),
    );
}

fn ip(net: &mut Network, id: u32, ip: &str) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}),
    );
}

fn snap(net: &mut Network, id: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": id}))["snapshot"].clone()
}

fn status(net: &mut Network, id: u32) -> String {
    snap(net, id)["wifi"]["status"]
        .as_str()
        .unwrap()
        .to_string()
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

/// AP0 (10) at the origin, offering "lab-wifi", and a Wi-Fi only Laptop0 (11) 100 units away.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 10, "access_point", "AP0");
    laptop(&mut net, 11, "Laptop0", "only");
    at(&mut net, 10, 0.0, 0.0);
    at(&mut net, 11, 100.0, 0.0);
    assert_eq!(ap(&mut net, 10, "lab-wifi", "open", "")["ok"], json!(true));
    net
}

#[test]
fn a_laptop_joins_an_open_network_in_range() {
    let mut net = lab();
    assert_eq!(status(&mut net, 11), "off");
    join(&mut net, 11, "lab-wifi", "");
    let s = snap(&mut net, 11);
    assert_eq!(s["wifi"]["status"], json!("joined"));
    assert_eq!(s["wifi"]["signal"], json!("strong"));
    assert_eq!(s["wifi"]["ap"], json!("AP0"));
    assert_eq!(s["link_up"], json!(true));
    let a = snap(&mut net, 10);
    assert_eq!(a["kind"], json!("access_point"));
    assert_eq!(a["clients"].as_array().unwrap().len(), 1);
    assert_eq!(a["clients"][0]["name"], json!("Laptop0"));
}

#[test]
fn the_signal_gets_weaker_with_distance_and_ends_at_the_edge() {
    let mut net = lab();
    join(&mut net, 11, "lab-wifi", "");
    for (x, expected) in [(200.0, "strong"), (300.0, "fair"), (450.0, "weak")] {
        at(&mut net, 11, x, 0.0);
        assert_eq!(
            snap(&mut net, 11)["wifi"]["signal"],
            json!(expected),
            "at {x}"
        );
    }
    at(&mut net, 11, 600.0, 0.0);
    let s = snap(&mut net, 11);
    assert_eq!(s["wifi"]["status"], json!("not_found"));
    assert_eq!(s["link_up"], json!(false));
}

#[test]
fn dragging_out_of_range_and_back_leaves_and_rejoins() {
    let mut net = lab();
    ip(&mut net, 11, "192.168.1.20");
    add(&mut net, 12, "pc", "PC0");
    wire(&mut net, 1, (12, "eth0"), (10, "eth0"));
    ip(&mut net, 12, "192.168.1.10");
    at(&mut net, 12, -50.0, 0.0);
    join(&mut net, 11, "lab-wifi", "");
    assert!(run(&mut net, 11, "ping -c 1 192.168.1.10").contains("1 received"));
    at(&mut net, 11, 700.0, 0.0);
    let out = run(&mut net, 11, "ping -c 1 192.168.1.10");
    assert!(out.contains("Network is down"), "{out}");
    at(&mut net, 11, 150.0, 0.0);
    assert!(run(&mut net, 11, "ping -c 1 192.168.1.10").contains("1 received"));
}

#[test]
fn a_wrong_passphrase_is_refused_and_the_right_one_joins() {
    let mut net = lab();
    assert_eq!(
        ap(&mut net, 10, "lab-wifi", "wpa2", "correct horse")["ok"],
        json!(true)
    );
    join(&mut net, 11, "lab-wifi", "wrong guess");
    assert_eq!(status(&mut net, 11), "wrong_key");
    assert_eq!(snap(&mut net, 11)["link_up"], json!(false));
    join(&mut net, 11, "lab-wifi", "correct horse");
    assert_eq!(status(&mut net, 11), "joined");
}

#[test]
fn changing_the_access_point_passphrase_removes_a_joined_laptop() {
    let mut net = lab();
    assert_eq!(
        ap(&mut net, 10, "lab-wifi", "wpa2", "correct horse")["ok"],
        json!(true)
    );
    join(&mut net, 11, "lab-wifi", "correct horse");
    assert_eq!(status(&mut net, 11), "joined");
    assert_eq!(
        ap(&mut net, 10, "lab-wifi", "wpa2", "something new")["ok"],
        json!(true)
    );
    assert_eq!(status(&mut net, 11), "wrong_key");
    assert_eq!(snap(&mut net, 10)["clients"].as_array().unwrap().len(), 0);
}

#[test]
fn an_open_network_needs_no_passphrase() {
    let mut net = lab();
    join(&mut net, 11, "lab-wifi", "anything");
    assert_eq!(status(&mut net, 11), "joined");
}

#[test]
fn a_name_that_nobody_offers_is_not_found() {
    let mut net = lab();
    join(&mut net, 11, "somewhere-else", "");
    assert_eq!(status(&mut net, 11), "not_found");
}

#[test]
fn the_networks_in_range_are_listed_with_their_signal() {
    let mut net = lab();
    add(&mut net, 13, "access_point", "AP1");
    at(&mut net, 13, 100.0, 300.0);
    assert_eq!(ap(&mut net, 13, "guest", "open", "")["ok"], json!(true));
    let s = snap(&mut net, 11);
    let list = s["wifi"]["networks"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["ssid"], json!("lab-wifi"));
    assert_eq!(list[0]["signal"], json!("strong"));
    assert_eq!(list[1]["ssid"], json!("guest"));
    assert_eq!(list[1]["signal"], json!("fair"));
    assert_eq!(list[1]["security"], json!("Open"));
}

#[test]
fn frames_cross_between_wireless_and_wired_devices() {
    let mut net = lab();
    add(&mut net, 12, "pc", "PC0");
    add(&mut net, 14, "switch", "Switch0");
    wire(&mut net, 1, (10, "eth0"), (14, "fa0/1"));
    wire(&mut net, 2, (12, "eth0"), (14, "fa0/2"));
    ip(&mut net, 11, "192.168.1.20");
    ip(&mut net, 12, "192.168.1.10");
    join(&mut net, 11, "lab-wifi", "");
    let out = run(&mut net, 12, "ping -c 2 192.168.1.20");
    assert!(out.contains("2 sent, 2 received"), "{out}");
    let a = snap(&mut net, 10);
    assert!(a["mac_table"].as_array().unwrap().len() >= 2, "{a}");
}

#[test]
fn a_wireless_hop_shows_up_as_a_transit_on_a_wireless_link() {
    let mut net = lab();
    add(&mut net, 12, "pc", "PC0");
    wire(&mut net, 1, (12, "eth0"), (10, "eth0"));
    ip(&mut net, 11, "192.168.1.20");
    ip(&mut net, 12, "192.168.1.10");
    join(&mut net, 11, "lab-wifi", "");
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 12, "line": "ping -c 1 192.168.1.20"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let wireless = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["link"].as_u64().unwrap() >= 1_000_000)
        .count();
    assert!(wireless > 0, "{events}");
}

#[test]
fn a_laptop_on_wifi_gets_its_address_from_a_dhcp_server() {
    let mut net = lab();
    add(&mut net, 12, "server", "Server0");
    wire(&mut net, 1, (12, "eth0"), (10, "eth0"));
    ip(&mut net, 12, "192.168.1.2");
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 12, "dhcp_enabled": true, "dhcp_first": "192.168.1.100", "dhcp_size": 10}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 11, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
    join(&mut net, 11, "lab-wifi", "");
    net.run_until_idle();
    let s = snap(&mut net, 11);
    assert_eq!(s["config"]["ip"], json!("192.168.1.100"));
    assert_eq!(s["config"]["dhcp_state"], json!("bound"));
}

#[test]
fn an_access_point_has_eight_radio_slots() {
    let mut net = lab();
    for i in 0..9u32 {
        laptop(&mut net, 20 + i, &format!("L{i}"), "only");
        at(&mut net, 20 + i, 50.0 + f64::from(i), 0.0);
        join(&mut net, 20 + i, "lab-wifi", "");
    }
    assert_eq!(snap(&mut net, 10)["clients"].as_array().unwrap().len(), 8);
    assert_eq!(
        status(&mut net, 28),
        "not_found",
        "the ninth finds no free slot"
    );
}

#[test]
fn a_joined_laptop_stays_a_little_past_the_edge() {
    let mut net = lab();
    join(&mut net, 11, "lab-wifi", "");
    at(&mut net, 11, 540.0, 0.0);
    assert_eq!(
        status(&mut net, 11),
        "joined",
        "20 units past the edge is still joined"
    );
    at(&mut net, 11, 600.0, 0.0);
    assert_eq!(status(&mut net, 11), "not_found");
    at(&mut net, 11, 540.0, 0.0);
    assert_eq!(
        status(&mut net, 11),
        "not_found",
        "a new join needs to be inside the edge"
    );
}

#[test]
fn a_laptop_picks_the_nearer_access_point_of_the_same_name() {
    let mut net = lab();
    add(&mut net, 13, "access_point", "AP1");
    at(&mut net, 13, 400.0, 0.0);
    assert_eq!(ap(&mut net, 13, "lab-wifi", "open", "")["ok"], json!(true));
    at(&mut net, 11, 350.0, 0.0);
    join(&mut net, 11, "lab-wifi", "");
    assert_eq!(snap(&mut net, 11)["wifi"]["ap"], json!("AP1"));
}

#[test]
fn a_laptop_with_ethernet_and_wifi_uses_the_cable_first() {
    let mut net = Network::new();
    laptop(&mut net, 11, "Laptop0", "also");
    add(&mut net, 10, "access_point", "AP0");
    add(&mut net, 12, "switch", "Switch0");
    add(&mut net, 13, "pc", "PC0");
    at(&mut net, 10, 0.0, 0.0);
    at(&mut net, 11, 80.0, 0.0);
    wire(&mut net, 1, (10, "eth0"), (12, "fa0/1"));
    wire(&mut net, 2, (13, "eth0"), (12, "fa0/2"));
    ip(&mut net, 11, "192.168.1.20");
    ip(&mut net, 13, "192.168.1.10");
    join(&mut net, 11, "", "");
    cmd(
        &mut net,
        json!({"cmd": "set_access_point", "device": 10, "ssid": "lab-wifi", "channel": 6, "security": "open", "passphrase": ""}),
    );
    join(&mut net, 11, "lab-wifi", "");
    // Radio only: the interface is wlan0.
    let out = run(&mut net, 11, "ip addr");
    assert!(out.contains("wlan0"), "{out}");
    wire(&mut net, 3, (11, "eth0"), (12, "fa0/3"));
    let out = run(&mut net, 11, "ip addr");
    assert!(out.contains("eth0"), "the cable takes over: {out}");
    assert!(run(&mut net, 11, "ping -c 1 192.168.1.10").contains("1 received"));
    cmd(&mut net, json!({"cmd": "disconnect", "link": 3}));
    let out = run(&mut net, 11, "ip addr");
    assert!(out.contains("wlan0"), "back on the radio: {out}");
    assert!(run(&mut net, 11, "ping -c 1 192.168.1.10").contains("1 received"));
}

#[test]
fn a_wifi_only_laptop_has_no_ethernet_port() {
    let mut net = lab();
    let snap_ports = send(
        &mut net,
        json!({"cmd": "connect", "link": 5, "cable": "auto", "a": {"device": 11, "port": "eth0"}, "b": {"device": 10, "port": "eth0"}}),
    );
    assert_eq!(snap_ports["ok"], json!(false));
    let radio = send(
        &mut net,
        json!({"cmd": "connect", "link": 6, "cable": "auto", "a": {"device": 11, "port": "wlan0"}, "b": {"device": 10, "port": "eth0"}}),
    );
    assert_eq!(radio["ok"], json!(false));
    assert!(radio["error"].as_str().unwrap().contains("radio"));
}

#[test]
fn removing_the_access_point_removes_the_link() {
    let mut net = lab();
    join(&mut net, 11, "lab-wifi", "");
    cmd(&mut net, json!({"cmd": "remove_device", "id": 10}));
    let s = snap(&mut net, 11);
    assert_eq!(s["link_up"], json!(false));
    assert_eq!(s["wifi"]["status"], json!("not_found"));
}

#[test]
fn settings_are_checked() {
    let mut net = lab();
    assert_eq!(ap(&mut net, 10, "", "open", "")["ok"], json!(false));
    assert_eq!(ap(&mut net, 10, "x", "wpa2", "short")["ok"], json!(false));
    let bad_channel = send(
        &mut net,
        json!({"cmd": "set_access_point", "device": 10, "ssid": "x", "channel": 14, "security": "open", "passphrase": ""}),
    );
    assert_eq!(bad_channel["ok"], json!(false));
    add(&mut net, 12, "pc", "PC0");
    let no_radio = send(
        &mut net,
        json!({"cmd": "set_wifi", "device": 12, "ssid": "x", "passphrase": ""}),
    );
    assert_eq!(no_radio["ok"], json!(false));
    let not_ap = send(
        &mut net,
        json!({"cmd": "set_access_point", "device": 12, "ssid": "x", "channel": 6, "security": "open", "passphrase": ""}),
    );
    assert_eq!(not_ap["ok"], json!(false));
}

#[test]
fn only_a_laptop_can_have_a_radio() {
    let mut net = Network::new();
    let reply = send(
        &mut net,
        json!({"cmd": "add_device", "id": 1, "kind": "pc", "name": "PC0", "wifi": "only"}),
    );
    assert_eq!(reply["ok"], json!(false));
}

#[test]
fn joining_and_leaving_are_announced() {
    let mut net = lab();
    join(&mut net, 11, "lab-wifi", "");
    let update = net.take_update();
    let text = serde_json::to_string(&update.events).unwrap();
    assert!(
        text.contains("Laptop0 joined lab-wifi through AP0, with a strong signal."),
        "{text}"
    );
    at(&mut net, 11, 900.0, 0.0);
    let update = net.take_update();
    let text = serde_json::to_string(&update.events).unwrap();
    assert!(
        text.contains("Laptop0 left its Wi-Fi network because it is out of range."),
        "{text}"
    );
}
