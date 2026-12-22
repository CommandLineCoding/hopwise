//! Stepping through events, the explanation each device gives, and going back.

use hopwise_engine::Network;
use hopwise_engine::event::PduStatus;
use serde_json::{Value, json};

fn cmd(net: &mut Network, value: Value) -> Value {
    let reply: Value = serde_json::from_str(&net.apply_json(&value.to_string())).unwrap();
    assert_eq!(reply["ok"], json!(true), "command failed: {reply}");
    reply
}

/// PC0 (id 1) and PC1 (id 2) on Switch0 (id 3), plus an idle PC2 (id 4) on the same switch.
fn lab() -> Network {
    let mut net = Network::new();
    for (id, kind, name, ip) in [
        (1, "pc", "PC0", "192.168.1.10"),
        (2, "pc", "PC1", "192.168.1.11"),
        (3, "switch", "Switch0", ""),
        (4, "pc", "PC2", "192.168.1.12"),
    ] {
        cmd(
            &mut net,
            json!({"cmd": "add_device", "id": id, "kind": kind, "name": name}),
        );
        if kind == "pc" {
            cmd(
                &mut net,
                json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}),
            );
        }
    }
    for (link, dev, port) in [(1, 1, "fa0/1"), (2, 2, "fa0/2"), (3, 4, "fa0/3")] {
        cmd(
            &mut net,
            json!({
                "cmd": "connect", "link": link, "cable": "straight",
                "a": {"device": dev, "port": "eth0"}, "b": {"device": 3, "port": port}
            }),
        );
    }
    net
}

fn step(net: &mut Network) -> bool {
    cmd(net, json!({"cmd": "step"}))["stepped"]
        .as_bool()
        .unwrap()
}

fn detail(net: &mut Network, index: usize) -> Value {
    cmd(net, json!({"cmd": "event_detail", "index": index}))["event"].clone()
}

fn steps_of(event: &Value) -> String {
    event["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(" | ")
}

fn count(net: &mut Network) -> usize {
    cmd(net, json!({"cmd": "event_log"}))["events"]
        .as_u64()
        .unwrap() as usize
}

#[test]
fn a_ping_made_in_a_terminal_is_the_first_event() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    assert_eq!(count(&mut net), 1);
    let first = detail(&mut net, 0);
    assert_eq!(first["at_device"], 1);
    assert_eq!(first["last_device"], Value::Null);
    assert_eq!(first["proto"], "arp");
    assert_eq!(first["inbound"], Value::Null);
    assert_eq!(first["outbound"].as_array().unwrap().len(), 1);
    assert!(
        steps_of(&first).contains("not in the ARP cache"),
        "{}",
        steps_of(&first)
    );
    assert_eq!(
        first["outbound"][0]["info"]["ethernet"]["dst"],
        "FFFF.FFFF.FFFF"
    );
}

#[test]
fn stepping_walks_through_arp_and_then_the_echo() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    let mut more = 0;
    while step(&mut net) {
        more += 1;
        assert!(more < 40, "the walk does not end");
    }
    // 1 made by PC0, then 4 ARP frames and 4 echo frames crossing two cables each, and the
    // flooded request also reaches PC2, so the PC2 copy adds one more arrival.
    let rows = cmd(&mut net, json!({"cmd": "event_log"}))["rows"]
        .as_array()
        .unwrap()
        .clone();
    let at: Vec<(u64, u64)> = rows
        .iter()
        .map(|r| {
            (
                r["last_device"].as_u64().unwrap_or(0),
                r["at_device"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(at[0], (0, 1), "PC0 makes the ARP request");
    assert_eq!(at[1], (1, 3), "the switch gets it");
    assert!(at.contains(&(3, 2)), "PC1 gets the request");
    assert!(
        at.contains(&(3, 4)),
        "the request is flooded to PC2 as well"
    );
    assert_eq!(
        rows.last().unwrap()["at_device"],
        1,
        "the echo reply ends at PC0"
    );
    assert_eq!(rows.last().unwrap()["proto"], "icmp");

    // Times never go backwards.
    let times: Vec<u64> = rows
        .iter()
        .map(|r| r["time_us"].as_u64().unwrap())
        .collect();
    assert!(times.windows(2).all(|w| w[0] <= w[1]), "{times:?}");
}

#[test]
fn each_device_explains_what_it_did() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    while step(&mut net) {}

    // The switch learns and floods the first frame.
    let at_switch = detail(&mut net, 1);
    let text = steps_of(&at_switch);
    assert!(
        text.contains("is not in the MAC table, so it is added with port fa0/1"),
        "{text}"
    );
    assert!(text.contains("broadcast address"), "{text}");
    assert!(
        text.contains("flooded out of every other port: fa0/2 fa0/3"),
        "{text}"
    );
    assert_eq!(at_switch["outbound"].as_array().unwrap().len(), 2);
    assert_eq!(
        at_switch["inbound"]["ethernet"]["ethertype"],
        "0x0806 (ARP)"
    );
    assert_eq!(at_switch["inbound"]["arp"]["target_ip"], "192.168.1.11");

    // PC1 answers.
    let rows = cmd(&mut net, json!({"cmd": "event_log"}))["rows"]
        .as_array()
        .unwrap()
        .clone();
    let at_pc1 = rows.iter().find(|r| r["at_device"] == 2).unwrap()["index"]
        .as_u64()
        .unwrap() as usize;
    let pc1 = detail(&mut net, at_pc1);
    let text = steps_of(&pc1);
    assert!(
        text.contains("asks who has 192.168.1.11. That is this PC"),
        "{text}"
    );
    assert!(text.contains("is stored in the ARP cache"), "{text}");
    assert_eq!(pc1["outbound"][0]["info"]["arp"]["operation"], "2 (reply)");

    // PC2 sees the broadcast and ignores it.
    let at_pc2 = rows.iter().find(|r| r["at_device"] == 4).unwrap()["index"]
        .as_u64()
        .unwrap() as usize;
    let text = steps_of(&detail(&mut net, at_pc2));
    assert!(
        text.contains("the message is about 192.168.1.11, and this PC is 192.168.1.12"),
        "{text}"
    );

    // The echo request carries the ICMP fields, and the reply ends the ping.
    let echo = rows.iter().find(|r| r["proto"] == "icmp").unwrap()["index"]
        .as_u64()
        .unwrap() as usize;
    let at_echo = detail(&mut net, echo);
    assert_eq!(at_echo["inbound"]["icmp"]["kind"], "8 (echo request)");
    assert_eq!(at_echo["inbound"]["ipv4"]["ttl"], 64);
    assert_eq!(at_echo["inbound"]["ipv4"]["protocol"], "1 (ICMP)");
    let last = detail(&mut net, rows.len() - 1);
    assert!(
        steps_of(&last).contains("It answers the ping"),
        "{}",
        steps_of(&last)
    );
}

#[test]
fn a_known_unicast_frame_goes_to_one_port_and_pc2_never_sees_it() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    while step(&mut net) {}
    let rows = cmd(&mut net, json!({"cmd": "event_log"}))["rows"]
        .as_array()
        .unwrap()
        .clone();
    let pc2_events = rows.iter().filter(|r| r["at_device"] == 4).count();
    assert_eq!(pc2_events, 1, "only the ARP broadcast reaches PC2");

    // The second ping needs no ARP, so its first frame is an echo request.
    let before = count(&mut net);
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    let made = detail(&mut net, before);
    assert_eq!(made["proto"], "icmp");
    assert!(
        steps_of(&made).contains("is in the ARP cache"),
        "{}",
        steps_of(&made)
    );
    while step(&mut net) {}
    let at_switch = detail(&mut net, before + 1);
    assert!(
        steps_of(&at_switch)
            .contains("is in the MAC table on fa0/2, so the frame is sent out of that port only"),
        "{}",
        steps_of(&at_switch)
    );
}

#[test]
fn going_back_restores_the_network_and_the_walk_repeats() {
    let mut net = lab();
    cmd(&mut net, json!({"cmd": "record", "on": true}));
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    // Events: 0 PC0 makes the request, 1 the switch, 2 PC1, 3 PC2, 4 the switch gets PC1's reply.
    for _ in 0..4 {
        assert!(step(&mut net));
    }
    assert_eq!(count(&mut net), 5);
    let table =
        cmd(&mut net, json!({"cmd": "snapshot", "device": 3}))["snapshot"]["mac_table"].clone();
    assert_eq!(
        table.as_array().unwrap().len(),
        2,
        "the switch has learned PC0 and PC1"
    );

    // Back twice: the switch has not yet seen PC1's reply, and PC2 has not yet seen the request.
    for _ in 0..2 {
        assert_eq!(
            cmd(&mut net, json!({"cmd": "back"}))["rewound"],
            json!(true)
        );
    }
    assert_eq!(count(&mut net), 3);
    let table =
        cmd(&mut net, json!({"cmd": "snapshot", "device": 3}))["snapshot"]["mac_table"].clone();
    assert_eq!(
        table.as_array().unwrap().len(),
        1,
        "only PC0 is known after three events"
    );

    // Walking forward again gives the same events.
    assert!(step(&mut net));
    assert!(step(&mut net));
    assert_eq!(count(&mut net), 5);
    assert_eq!(detail(&mut net, 3)["at_device"], 4);
    assert_eq!(
        detail(&mut net, 4)["summary"],
        "192.168.1.11 is at 0001.4A00.0002"
    );
}

#[test]
fn going_back_to_before_the_command_undoes_it() {
    let mut net = lab();
    cmd(&mut net, json!({"cmd": "record", "on": true}));
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    assert_eq!(count(&mut net), 1);
    assert_eq!(
        cmd(&mut net, json!({"cmd": "back"}))["rewound"],
        json!(true)
    );
    assert_eq!(count(&mut net), 0);
    // Nothing more to go back to.
    assert_eq!(
        cmd(&mut net, json!({"cmd": "back"}))["rewound"],
        json!(false)
    );
}

#[test]
fn back_does_nothing_unless_the_history_is_on() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    assert!(step(&mut net));
    assert_eq!(
        cmd(&mut net, json!({"cmd": "back"}))["rewound"],
        json!(false)
    );
    assert_eq!(count(&mut net), 2);
}

#[test]
fn a_step_with_nothing_left_changes_nothing() {
    let mut net = lab();
    cmd(&mut net, json!({"cmd": "record", "on": true}));
    assert!(!step(&mut net));
    assert_eq!(
        cmd(&mut net, json!({"cmd": "back"}))["rewound"],
        json!(false)
    );
    // A command that sends no frame leaves no event and no history.
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ip addr"}),
    );
    assert_eq!(count(&mut net), 0);
    assert_eq!(
        cmd(&mut net, json!({"cmd": "back"}))["rewound"],
        json!(false)
    );
}

#[test]
fn simple_pdus_show_up_as_events_too() {
    let mut net = lab();
    cmd(&mut net, json!({"cmd": "send_pdu", "src": 1, "dst": 2}));
    assert_eq!(count(&mut net), 1);
    assert_eq!(detail(&mut net, 0)["proto"], "arp");
}

#[test]
fn an_event_that_does_not_exist_is_an_error() {
    let mut net = lab();
    let reply: Value =
        serde_json::from_str(&net.apply_json(r#"{"cmd":"event_detail","index":5}"#)).unwrap();
    assert_eq!(reply["ok"], json!(false));
}

#[test]
fn transits_carry_the_headers_for_captures() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1 192.168.1.11"}),
    );
    let update = net.run_until_idle();
    let json = serde_json::to_value(&update.events).unwrap();
    let transit = json
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "transit")
        .unwrap();
    assert!(
        transit["frame"]["ethernet"]["src"]
            .as_str()
            .unwrap()
            .contains('.')
    );
    assert!(
        json.as_array()
            .unwrap()
            .iter()
            .any(|e| e["type"] == "frame_event")
    );
}

#[test]
fn the_log_keeps_to_its_limit() {
    let mut net = lab();
    // 4,000 is the limit. A ping loop makes several events each second of simulated time.
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "ping -c 1000 192.168.1.11"}),
    );
    let _ = net.run_until_idle();
    let rows = cmd(&mut net, json!({"cmd": "event_log"}));
    let kept = rows["rows"].as_array().unwrap().len();
    let total = rows["events"].as_u64().unwrap() as usize;
    assert!(
        total > 4000,
        "the ping should make more than 4000 events, made {total}"
    );
    assert!(kept <= 4000);
    // An entry that was dropped cannot be read, and a recent one can.
    let reply: Value =
        serde_json::from_str(&net.apply_json(r#"{"cmd":"event_detail","index":0}"#)).unwrap();
    assert_eq!(reply["ok"], json!(false));
    assert!(detail(&mut net, total - 1)["index"].as_u64().is_some());
}

#[test]
fn back_works_one_event_at_a_time_after_playing() {
    let mut net = lab();
    cmd(&mut net, json!({"cmd": "record", "on": true}));
    cmd(&mut net, json!({"cmd": "send_pdu", "src": 1, "dst": 2}));
    // Play everything at once, as the Play button does with a long wait.
    net.advance(60_000_000.0, 1000.0);
    let total = count(&mut net);
    assert!(total > 3, "expected several events, got {total}");

    let mut expected = total;
    while expected > 1 {
        let back = cmd(&mut net, json!({"cmd": "back"}));
        assert_eq!(back["rewound"], true);
        expected -= 1;
        assert_eq!(back["events"].as_u64().unwrap() as usize, expected);
    }
    // The rest of the run is still queued, so it plays out the same way again.
    let update = net.run_until_idle();
    assert_eq!(count(&mut net), total);
    let pdus = update
        .pdus
        .expect("the PDU list changed when the reply arrived");
    assert!(pdus.iter().all(|p| p.status == PduStatus::Successful));
}
