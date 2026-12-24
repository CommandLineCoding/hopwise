//! A loop of switches with spanning tree off: how much the page is sent, and what the message says.

use hopwise_engine::Network;
use hopwise_engine::event::SimEvent;
use serde_json::{Value, json};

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
        json!({"cmd": "connect", "link": link, "cable": "auto", "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}}),
    );
}

/// Two PCs and three switches in a triangle, with spanning tree off.
fn looped() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    for (id, name) in [(10, "SwitchA"), (11, "SwitchB"), (12, "SwitchC")] {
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

/// Four switches that are all joined to each other, so a broadcast multiplies at every hop.
fn meshed() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    for (id, name) in [
        (10, "SwitchA"),
        (11, "SwitchB"),
        (12, "SwitchC"),
        (13, "SwitchD"),
    ] {
        add(&mut net, id, "switch", name);
    }
    wire(&mut net, 20, (1, "eth0"), (10, "fa0/1"));
    wire(&mut net, 21, (2, "eth0"), (12, "fa0/1"));
    let mut link = 30;
    for (i, a) in [10u32, 11, 12, 13].iter().enumerate() {
        for (j, b) in [10u32, 11, 12, 13].iter().enumerate() {
            if i < j {
                let (pa, pb) = (format!("fa0/{}", 2 + j - 1), format!("fa0/{}", 2 + i));
                wire(&mut net, link, (*a, &pa), (*b, &pb));
                link += 1;
            }
        }
    }
    for (id, ip) in [(1, "192.168.1.10"), (2, "192.168.1.11")] {
        cmd(
            &mut net,
            json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}),
        );
    }
    net
}

fn ping_into_the_loop(net: &mut Network) -> hopwise_engine::event::Update {
    cmd(
        net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    net.run_until_idle()
}

#[test]
fn a_storm_sends_the_page_a_sample_and_not_every_frame() {
    let mut net = looped();
    let update = ping_into_the_loop(&mut net);
    let transits = update
        .events
        .iter()
        .filter(|e| matches!(e, SimEvent::Transit { .. }))
        .count();
    assert!(
        transits <= 120,
        "{transits} frames were sent to the page in one update"
    );
    let size = serde_json::to_string(&update).unwrap().len();
    assert!(size < 400_000, "the update was {size} bytes");
}

#[test]
fn the_page_is_told_it_sees_a_sample() {
    let mut net = looped();
    let update = ping_into_the_loop(&mut net);
    let notes: Vec<&str> = update
        .events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Notice { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        notes.iter().any(|t| t.contains("shows a sample")),
        "{notes:?}"
    );
}

#[test]
fn the_loop_message_names_the_switches_and_says_what_to_do() {
    let mut net = meshed();
    let update = ping_into_the_loop(&mut net);
    let text = update
        .events
        .iter()
        .find_map(|e| match e {
            SimEvent::Notice { text, .. } if text.contains("Too many frames") => Some(text.clone()),
            _ => None,
        })
        .expect("a message that the frames were dropped");
    assert!(text.contains("through Switch"), "{text}");
    assert!(
        ["SwitchA", "SwitchB", "SwitchC", "SwitchD"]
            .iter()
            .any(|n| text.contains(n)),
        "{text}"
    );
    assert!(text.contains("spanning tree"), "{text}");
    assert!(text.contains("remove one cable"), "{text}");
}

#[test]
fn the_message_about_a_frame_that_went_round_says_what_to_do_too() {
    let mut net = looped();
    let update = ping_into_the_loop(&mut net);
    let text = update
        .events
        .iter()
        .find_map(|e| match e {
            SimEvent::Notice { text, .. } if text.contains("without arriving") => {
                Some(text.clone())
            }
            _ => None,
        })
        .expect("a message about a frame that went round");
    assert!(text.contains("spanning tree"), "{text}");
}

#[test]
fn an_ordinary_ping_is_not_cut_short() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "pc", "PC1");
    add(&mut net, 3, "switch", "Switch0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (2, "eth0"), (3, "fa0/2"));
    for (id, ip) in [(1, "192.168.1.10"), (2, "192.168.1.11")] {
        cmd(
            &mut net,
            json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}),
        );
    }
    let update = ping_into_the_loop(&mut net);
    let notes = update
        .events
        .iter()
        .filter(|e| matches!(e, SimEvent::Notice { .. }))
        .count();
    assert_eq!(notes, 0);
    assert!(
        update
            .terminal
            .iter()
            .any(|t| t.text.contains("1 received"))
    );
}
