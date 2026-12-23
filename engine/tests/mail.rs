//! Mail: a server with mailboxes, SMTP to send, POP3 to fetch.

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

fn set_ip(net: &mut Network, id: u32, ip: &str, dns: &str) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": dns}),
    );
}

fn services(net: &mut Network, enabled: bool, users: Value) -> Value {
    send(
        net,
        json!({"cmd": "set_services", "device": 4, "dhcp_enabled": false, "dhcp_first": "", "dhcp_size": 50,
               "dns_enabled": true, "dns_records": [{"name": "mail.lab.local", "ip": "192.168.1.2"}],
               "email_enabled": enabled, "email_domain": "lab.local", "email_users": users}),
    )
}

/// Laptop0 (1) and Laptop1 (2) on Switch0 (3), with Server0 (4) as the mail and DNS server.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "laptop", "Laptop0");
    add(&mut net, 2, "laptop", "Laptop1");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (2, "eth0"), (3, "fa0/2"));
    wire(&mut net, 3, (4, "eth0"), (3, "fa0/3"));
    set_ip(&mut net, 1, "192.168.1.10", "192.168.1.2");
    set_ip(&mut net, 2, "192.168.1.11", "192.168.1.2");
    set_ip(&mut net, 4, "192.168.1.2", "");
    let reply = services(&mut net, true, json!(["alice", "bob"]));
    assert_eq!(reply["ok"], json!(true), "{reply}");
    net
}

/// The `mail` events of the next run.
fn mail_events(net: &mut Network) -> Vec<Value> {
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "mail")
        .cloned()
        .collect()
}

fn compose(net: &mut Network, device: u32, server: &str, from: &str, to: &str) -> Vec<Value> {
    cmd(
        net,
        json!({"cmd": "mail_send", "device": device, "server": server, "from": from, "to": to,
               "subject": "Lab notes", "body": "See you at 5.\nBring the cables."}),
    );
    mail_events(net)
}

fn fetch(net: &mut Network, device: u32, server: &str, user: &str) -> Vec<Value> {
    cmd(
        net,
        json!({"cmd": "mail_fetch", "device": device, "server": server, "user": user}),
    );
    mail_events(net)
}

#[test]
fn a_message_is_sent_and_then_fetched() {
    let mut net = lab();
    let sent = compose(
        &mut net,
        1,
        "mail.lab.local",
        "alice@lab.local",
        "bob@lab.local",
    );
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0]["ok"], json!(true), "{}", sent[0]);
    assert_eq!(sent[0]["action"], json!("send"));
    let got = fetch(&mut net, 2, "192.168.1.2", "bob@lab.local");
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["ok"], json!(true), "{}", got[0]);
    let messages = got[0]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "{got:?}");
    assert_eq!(messages[0]["from"], json!("alice@lab.local"));
    assert_eq!(messages[0]["to"], json!("bob@lab.local"));
    assert_eq!(messages[0]["subject"], json!("Lab notes"));
    assert_eq!(
        messages[0]["body"],
        json!("See you at 5.\nBring the cables.")
    );
}

#[test]
fn an_empty_mailbox_gives_an_empty_list() {
    let mut net = lab();
    let got = fetch(&mut net, 1, "mail.lab.local", "alice@lab.local");
    assert_eq!(got[0]["ok"], json!(true), "{}", got[0]);
    assert_eq!(got[0]["messages"], json!([]));
}

#[test]
fn messages_stay_on_the_server_and_pile_up() {
    let mut net = lab();
    compose(
        &mut net,
        1,
        "192.168.1.2",
        "alice@lab.local",
        "bob@lab.local",
    );
    compose(
        &mut net,
        1,
        "192.168.1.2",
        "alice@lab.local",
        "bob@lab.local",
    );
    let got = fetch(&mut net, 2, "192.168.1.2", "bob@lab.local");
    assert_eq!(got[0]["messages"].as_array().unwrap().len(), 2);
    let again = fetch(&mut net, 2, "192.168.1.2", "bob@lab.local");
    assert_eq!(again[0]["messages"].as_array().unwrap().len(), 2);
}

#[test]
fn a_user_without_a_mailbox_is_refused() {
    let mut net = lab();
    let sent = compose(
        &mut net,
        1,
        "192.168.1.2",
        "alice@lab.local",
        "carol@lab.local",
    );
    assert_eq!(sent[0]["ok"], json!(false));
    assert!(
        sent[0]["error"].as_str().unwrap().contains("550"),
        "{}",
        sent[0]
    );
}

#[test]
fn mail_for_another_domain_is_refused() {
    let mut net = lab();
    let sent = compose(
        &mut net,
        1,
        "192.168.1.2",
        "alice@lab.local",
        "bob@other.example",
    );
    assert_eq!(sent[0]["ok"], json!(false));
    assert!(
        sent[0]["error"].as_str().unwrap().contains("550"),
        "{}",
        sent[0]
    );
}

#[test]
fn fetching_for_an_unknown_user_fails() {
    let mut net = lab();
    let got = fetch(&mut net, 1, "192.168.1.2", "carol@lab.local");
    assert_eq!(got[0]["ok"], json!(false));
    assert!(
        got[0]["error"].as_str().unwrap().contains("no such user"),
        "{}",
        got[0]
    );
}

#[test]
fn a_server_with_mail_off_refuses_the_connection() {
    let mut net = lab();
    services(&mut net, false, json!(["alice", "bob"]));
    let sent = compose(
        &mut net,
        1,
        "192.168.1.2",
        "alice@lab.local",
        "bob@lab.local",
    );
    assert_eq!(sent[0]["ok"], json!(false));
    assert!(
        sent[0]["error"]
            .as_str()
            .unwrap()
            .contains("Connection refused"),
        "{}",
        sent[0]
    );
}

#[test]
fn nobody_at_the_address_times_out() {
    let mut net = lab();
    let sent = compose(
        &mut net,
        1,
        "192.168.1.99",
        "alice@lab.local",
        "bob@lab.local",
    );
    assert_eq!(sent[0]["ok"], json!(false));
    assert!(
        sent[0]["error"].as_str().unwrap().contains("Timeout"),
        "{}",
        sent[0]
    );
}

#[test]
fn an_unknown_server_name_cannot_be_resolved() {
    let mut net = lab();
    let sent = compose(
        &mut net,
        1,
        "nothing.lab.local",
        "alice@lab.local",
        "bob@lab.local",
    );
    assert_eq!(sent[0]["ok"], json!(false));
    assert!(
        sent[0]["error"].as_str().unwrap().contains("resolve"),
        "{}",
        sent[0]
    );
}

#[test]
fn addresses_have_to_look_like_addresses() {
    let mut net = lab();
    let reply = send(
        &mut net,
        json!({"cmd": "mail_send", "device": 1, "server": "192.168.1.2", "from": "alice", "to": "bob@lab.local", "subject": "", "body": ""}),
    );
    assert_eq!(reply["ok"], json!(false));
    assert!(
        reply["error"].as_str().unwrap().contains("name@lab.local"),
        "{reply}"
    );
}

#[test]
fn the_dialog_is_one_segment_for_each_line() {
    let mut net = lab();
    // Warm up ARP and DNS so the dialog is only TCP.
    fetch(&mut net, 1, "mail.lab.local", "alice@lab.local");
    cmd(
        &mut net,
        json!({"cmd": "mail_send", "device": 1, "server": "mail.lab.local", "from": "alice@lab.local",
               "to": "bob@lab.local", "subject": "Hi", "body": "x"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let list: Vec<String> = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["link"] == json!(1))
        .filter_map(|e| e["summary"].as_str().map(str::to_string))
        .filter(|s| s.starts_with("SMTP"))
        .collect();
    let want = [
        "SMTP: 220 lab.local SMTP ready",
        "SMTP: HELO laptop0",
        "SMTP: 250 lab.local Hello",
        "SMTP: MAIL FROM:<alice@lab.local>",
        "SMTP: 250 OK",
        "SMTP: RCPT TO:<bob@lab.local>",
        "SMTP: 250 OK",
        "SMTP: DATA",
        "SMTP: 354 End data with a line holding only a dot",
        "SMTP: From: alice@lab.local",
        "SMTP: 250 Queued",
        "SMTP: QUIT",
        "SMTP: 221 Bye",
    ];
    assert_eq!(list, want, "{list:?}");
}

#[test]
fn the_server_snapshot_counts_messages() {
    let mut net = lab();
    compose(
        &mut net,
        1,
        "192.168.1.2",
        "alice@lab.local",
        "bob@lab.local",
    );
    let snap = cmd(&mut net, json!({"cmd": "snapshot", "device": 4}))["snapshot"].clone();
    let boxes = snap["services"]["mailboxes"].as_array().unwrap();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[1], json!({"user": "bob", "messages": 1}));
    assert_eq!(snap["services"]["email_domain"], json!("lab.local"));
}

#[test]
fn users_are_checked_and_removed_mailboxes_are_dropped() {
    let mut net = lab();
    let bad = services(&mut net, true, json!(["alice", "bad name"]));
    assert_eq!(bad["ok"], json!(false), "{bad}");
    let twice = services(&mut net, true, json!(["alice", "ALICE"]));
    assert_eq!(twice["ok"], json!(false), "{twice}");
    compose(
        &mut net,
        1,
        "192.168.1.2",
        "alice@lab.local",
        "bob@lab.local",
    );
    services(&mut net, true, json!(["alice"]));
    services(&mut net, true, json!(["alice", "bob"]));
    let got = fetch(&mut net, 2, "192.168.1.2", "bob@lab.local");
    assert_eq!(got[0]["messages"], json!([]));
}

#[test]
fn mail_crosses_a_router() {
    let mut net = Network::new();
    add(&mut net, 1, "laptop", "Laptop0");
    add(&mut net, 2, "router", "Router0");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (2, "g0/0"));
    wire(&mut net, 2, (4, "eth0"), (2, "g0/1"));
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/0", "ip": "10.0.1.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/1", "ip": "10.0.2.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 1, "ip": "10.0.1.10", "mask": "255.255.255.0", "gateway": "10.0.1.1", "dns": ""}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 4, "ip": "10.0.2.10", "mask": "255.255.255.0", "gateway": "10.0.2.1", "dns": ""}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_services", "device": 4, "dhcp_enabled": false, "dhcp_first": "", "dhcp_size": 50,
               "email_enabled": true, "email_domain": "lab.local", "email_users": ["alice"]}),
    );
    let sent = compose(
        &mut net,
        1,
        "10.0.2.10",
        "alice@lab.local",
        "alice@lab.local",
    );
    assert_eq!(sent[0]["ok"], json!(true), "{}", sent[0]);
    let got = fetch(&mut net, 1, "10.0.2.10", "alice@lab.local");
    assert_eq!(got[0]["messages"].as_array().unwrap().len(), 1);
}
