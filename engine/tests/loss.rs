//! Cables that lose or delay frames, and TCP that sends again.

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

/// PC0 (1) on link 1 to Switch0 (3), Server0 (4) on link 2. The server has a page and mail.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (4, "eth0"), (3, "fa0/2"));
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 1, "ip": "192.168.1.10", "mask": "255.255.255.0", "gateway": "", "dns": ""}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 4, "ip": "192.168.1.2", "mask": "255.255.255.0", "gateway": "", "dns": ""}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 4, "dhcp_enabled": false, "dhcp_first": "", "dhcp_size": 50,
               "http_enabled": true, "http_page": "the page", "email_enabled": true, "email_domain": "lab.local", "email_users": ["alice"]}),
    );
    // The ARP exchange is done first, so only the connection is counted below.
    run(&mut net, 1, "ping -c 1 192.168.1.2");
    net
}

/// The summaries of the frames that crossed a link during the next command.
fn summaries(net: &mut Network, link: u32, line: &str) -> (Vec<String>, String) {
    cmd(net, json!({"cmd": "terminal", "device": 1, "line": line}));
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let list = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["link"] == json!(link))
        .filter_map(|e| e["summary"].as_str().map(str::to_string))
        .collect();
    let out = update.terminal.iter().map(|t| t.text.clone()).collect();
    (list, out)
}

#[test]
fn a_cable_that_loses_everything_stops_a_ping() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_link", "link": 1, "loss": 100, "delay_ms": 0}),
    );
    let out = run(&mut net, 1, "ping -c 2 192.168.1.2");
    assert!(out.contains("0 received"), "{out}");
}

#[test]
fn a_lost_frame_is_flagged_on_the_cable() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "drop_frames", "link": 1, "skip": 0, "count": 1}),
    );
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 2 192.168.1.2"}),
    );
    let events = serde_json::to_value(&net.run_until_idle().events).unwrap();
    let on_link: Vec<&Value> = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["link"] == json!(1))
        .collect();
    assert_eq!(on_link[0]["lost"], json!(true));
    assert_eq!(on_link[1]["lost"], json!(false));
}

#[test]
fn a_share_of_frames_is_lost_the_same_way_every_time() {
    let count = |net: &mut Network| {
        run(net, 1, "ping -c 20 192.168.1.2")
            .lines()
            .find(|l| l.contains("sent,"))
            .unwrap()
            .to_string()
    };
    let mut a = lab();
    cmd(
        &mut a,
        json!({"cmd": "set_link", "link": 1, "loss": 40, "delay_ms": 0}),
    );
    let mut b = lab();
    cmd(
        &mut b,
        json!({"cmd": "set_link", "link": 1, "loss": 40, "delay_ms": 0}),
    );
    let (x, y) = (count(&mut a), count(&mut b));
    assert_eq!(x, y);
    assert!(!x.contains("20 received"), "{x}");
    assert!(!x.contains(" 0 received"), "{x}");
}

#[test]
fn delay_adds_to_the_round_trip() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_link", "link": 1, "loss": 0, "delay_ms": 100}),
    );
    let out = run(&mut net, 1, "ping -c 1 192.168.1.2");
    let ms: f64 = out
        .split("time=")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(ms >= 200.0, "{out}");
}

#[test]
fn a_lost_request_is_sent_again() {
    let mut net = lab();
    // Frames on link 1: SYN, SYN and ACK, ACK, then the request. Lose the request.
    cmd(
        &mut net,
        json!({"cmd": "drop_frames", "link": 1, "skip": 3, "count": 1}),
    );
    let (list, out) = summaries(&mut net, 1, "curl http://192.168.1.2/");
    assert!(out.contains("the page"), "{out}");
    assert_eq!(
        list.iter().filter(|s| s.as_str() == "HTTP GET /").count(),
        2,
        "{list:?}"
    );
}

#[test]
fn a_lost_answer_makes_the_client_ask_again_and_the_server_answer_again() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "drop_frames", "link": 1, "skip": 4, "count": 1}),
    );
    let (list, out) = summaries(&mut net, 1, "curl http://192.168.1.2/");
    assert!(out.contains("the page"), "{out}");
    assert_eq!(
        out.matches("the page").count(),
        1,
        "the page is printed once: {out}"
    );
    assert_eq!(
        list.iter().filter(|s| s.starts_with("HTTP 200")).count(),
        2,
        "{list:?}"
    );
}

#[test]
fn a_lost_syn_and_ack_is_answered_when_the_syn_comes_again() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "drop_frames", "link": 1, "skip": 1, "count": 1}),
    );
    let out = run(&mut net, 1, "curl http://192.168.1.2/");
    assert!(out.contains("the page"), "{out}");
}

#[test]
fn a_cable_that_loses_everything_ends_a_request_with_a_timeout() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_link", "link": 1, "loss": 100, "delay_ms": 0}),
    );
    let out = run(&mut net, 1, "curl http://192.168.1.2/");
    assert!(out.contains("curl: (28)"), "{out}");
}

#[test]
fn a_dialog_of_several_lines_survives_a_lost_line() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "drop_frames", "link": 1, "skip": 7, "count": 1}),
    );
    cmd(
        &mut net,
        json!({"cmd": "mail_send", "device": 1, "server": "192.168.1.2", "from": "bob@lab.local", "to": "alice@lab.local", "subject": "Hi", "body": "there"}),
    );
    let events = serde_json::to_value(&net.run_until_idle().events).unwrap();
    let mail = events
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "mail")
        .unwrap();
    assert_eq!(mail["ok"], json!(true), "{mail}");
}

#[test]
fn the_settings_are_checked() {
    let mut net = lab();
    let bad = send(
        &mut net,
        json!({"cmd": "set_link", "link": 1, "loss": 101, "delay_ms": 0}),
    );
    assert_eq!(bad["ok"], json!(false));
    let slow = send(
        &mut net,
        json!({"cmd": "set_link", "link": 1, "loss": 0, "delay_ms": 5000}),
    );
    assert_eq!(slow["ok"], json!(false));
    let missing = send(
        &mut net,
        json!({"cmd": "set_link", "link": 99, "loss": 0, "delay_ms": 0}),
    );
    assert_eq!(missing["ok"], json!(false));
}

#[test]
fn a_cable_that_is_too_long_has_no_link_until_it_is_shorter() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_cable_length", "link": 1, "too_long": true}),
    );
    let out = run(&mut net, 1, "ping -c 1 192.168.1.2");
    assert!(
        out.contains("0 received") || out.contains("Network is down"),
        "{out}"
    );
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 1}))["snapshot"].clone();
    assert_eq!(snap["link_up"], json!(false));
    cmd(
        &mut net,
        json!({"cmd": "set_cable_length", "link": 1, "too_long": false}),
    );
    let out = run(&mut net, 1, "ping -c 1 192.168.1.2");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn a_cable_that_is_too_long_stays_down_when_a_port_is_switched_on_again() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "set_cable_length", "link": 2, "too_long": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_port", "device": 3, "port": "fa0/2", "up": false}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_port", "device": 3, "port": "fa0/2", "up": true}),
    );
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 4}))["snapshot"].clone();
    assert_eq!(snap["link_up"], json!(false));
}
