//! Two or three PCs and a switch: addressing, ARP, MAC learning and ping.

use hopwise_engine::event::{PduStatus, SimEvent, Update};
use hopwise_engine::frame::Proto;
use hopwise_engine::{Command, Network};
use serde_json::{Value, json};

struct Lab {
    net: Network,
    events: Vec<SimEvent>,
    output: String,
    pdus: Vec<(u32, PduStatus)>,
}

impl Lab {
    fn new() -> Self {
        Lab {
            net: Network::new(),
            events: Vec::new(),
            output: String::new(),
            pdus: Vec::new(),
        }
    }

    fn cmd(&mut self, value: Value) -> Value {
        let reply = self.net.apply_json(&value.to_string());
        let parsed: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(parsed["ok"], json!(true), "command failed: {reply}");
        parsed
    }

    fn try_cmd(&mut self, value: Value) -> Value {
        serde_json::from_str(&self.net.apply_json(&value.to_string())).unwrap()
    }

    fn pc(&mut self, id: u32, name: &str, ip: &str) {
        self.cmd(json!({"cmd": "add_device", "id": id, "kind": "pc", "name": name}));
        self.cmd(json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": "", "dns": ""}));
    }

    fn switch(&mut self, id: u32, name: &str) {
        self.cmd(json!({"cmd": "add_device", "id": id, "kind": "switch", "name": name}));
    }

    fn cable(&mut self, link: u32, a: (u32, &str), b: (u32, &str), cable: &str) -> Value {
        self.cmd(json!({
            "cmd": "connect", "link": link, "cable": cable,
            "a": {"device": a.0, "port": a.1}, "b": {"device": b.0, "port": b.1}
        }))
    }

    fn absorb(&mut self, update: Update) {
        for t in update.terminal {
            self.output.push_str(&t.text);
        }
        if let Some(p) = update.pdus {
            self.pdus = p.iter().map(|v| (v.id, v.status)).collect();
        }
        self.events.extend(update.events);
    }

    /// Types a line on a PC, lets the simulation finish, and returns what the terminal printed.
    fn run_line(&mut self, device: u32, line: &str) -> String {
        self.output.clear();
        self.cmd(json!({"cmd": "terminal", "device": device, "line": line}));
        let update = self.net.run_until_idle();
        self.absorb(update);
        self.output.clone()
    }

    fn settle(&mut self) {
        let update = self.net.run_until_idle();
        self.absorb(update);
    }

    fn snapshot(&mut self, device: u32) -> Value {
        self.cmd(json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
    }

    fn transits(&self, proto: Proto) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(e, SimEvent::Transit { proto: p, .. } if *p == proto))
            .count()
    }
}

/// PC0 and PC1 on one switch.
fn two_pcs() -> Lab {
    let mut lab = Lab::new();
    lab.pc(1, "PC0", "192.168.1.10");
    lab.pc(2, "PC1", "192.168.1.11");
    lab.switch(3, "Switch0");
    lab.cable(1, (1, "eth0"), (3, "fa0/1"), "straight");
    lab.cable(2, (2, "eth0"), (3, "fa0/2"), "straight");
    lab
}

#[test]
fn ping_across_a_switch() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ping -c 4 192.168.1.11");
    assert!(out.contains("PING 192.168.1.11 56 bytes of data."), "{out}");
    assert_eq!(
        out.matches("64 bytes from 192.168.1.11").count(),
        4,
        "{out}"
    );
    assert!(out.contains("4 sent, 4 received, 0% loss"), "{out}");
    assert!(
        out.trim_end().ends_with("pc0:~$"),
        "prompt returns: {out:?}"
    );
}

#[test]
fn first_ping_pays_for_arp_and_later_pings_do_not() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ping -c 2 192.168.1.11");
    assert!(out.contains("2 received"), "{out}");
    // ARP request flooded: PC0 to switch, switch to PC1. Reply: PC1 to switch, switch to PC0.
    assert_eq!(lab.transits(Proto::Arp), 4);
    // Two echoes, two replies, each crossing two cables.
    assert_eq!(lab.transits(Proto::Icmp), 8);

    // The first reply includes the ARP wait, so it takes longer than the second.
    let times: Vec<f64> = out
        .lines()
        .filter_map(|l| l.split("time=").nth(1))
        .map(|t| t.trim_end_matches(" ms").parse().unwrap())
        .collect();
    assert_eq!(times.len(), 2);
    assert!(
        times[0] > times[1],
        "first {} second {}",
        times[0],
        times[1]
    );
    assert_eq!(times[1], 2.0);
}

#[test]
fn the_switch_learns_both_addresses() {
    let mut lab = two_pcs();
    lab.run_line(1, "ping -c 1 192.168.1.11");
    let learned: Vec<(&String, &String)> = lab
        .events
        .iter()
        .filter_map(|e| match e {
            SimEvent::MacLearned { mac, port, .. } => Some((mac, port)),
            _ => None,
        })
        .collect();
    assert_eq!(learned.len(), 2, "{learned:?}");
    assert_eq!(learned[0].1, "fa0/1"); // PC0's ARP request is the first frame the switch sees
    assert_eq!(learned[1].1, "fa0/2");

    let snap = lab.snapshot(3);
    let rows = snap["mac_table"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["port"], "fa0/1");
    assert_eq!(rows[1]["port"], "fa0/2");
    let ports = snap["ports"].as_array().unwrap();
    assert_eq!(ports[0]["connected_to"], "PC0");
    assert_eq!(ports[0]["up"], json!(true));
    assert_eq!(ports[2]["connected_to"], Value::Null);
}

#[test]
fn hosts_fill_their_arp_caches() {
    let mut lab = two_pcs();
    lab.run_line(1, "ping -c 1 192.168.1.11");
    for (device, peer_ip) in [(1, "192.168.1.11"), (2, "192.168.1.10")] {
        let snap = lab.snapshot(device);
        let arp = snap["arp"].as_array().unwrap();
        assert_eq!(arp.len(), 1);
        assert_eq!(arp[0]["ip"], peer_ip);
    }
}

#[test]
fn unicast_stays_off_other_ports_once_learned() {
    let mut lab = two_pcs();
    lab.pc(4, "PC2", "192.168.1.12");
    lab.cable(3, (4, "eth0"), (3, "fa0/3"), "straight");
    lab.run_line(1, "ping -c 1 192.168.1.11");

    // PC2 saw the ARP broadcast and nothing else.
    let traffic = lab.snapshot(4)["traffic"].as_array().unwrap().clone();
    assert!(traffic.iter().all(|t| t["proto"] == "arp"), "{traffic:?}");
    assert_eq!(traffic.len(), 1, "only the broadcast request: {traffic:?}");

    // PC2 did not cache an answer for a request that was not meant for it.
    assert!(lab.snapshot(4)["arp"].as_array().unwrap().is_empty());
}

#[test]
fn ping_to_a_missing_host_reports_unreachable() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ping -c 2 192.168.1.99");
    assert_eq!(
        out.matches("Destination Host Unreachable").count(),
        2,
        "{out}"
    );
    assert!(out.contains("2 sent, 0 received, 100% loss"), "{out}");
}

#[test]
fn ping_a_host_whose_cable_was_pulled() {
    let mut lab = two_pcs();
    lab.cmd(json!({"cmd": "disconnect", "link": 2}));
    let out = lab.run_line(1, "ping -c 1 192.168.1.11");
    assert!(out.contains("Destination Host Unreachable"), "{out}");
}

#[test]
fn off_subnet_without_a_gateway_is_unreachable() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ping 10.1.1.1");
    assert!(
        out.contains("ping: connect: Network is unreachable"),
        "{out}"
    );
    assert!(!out.contains("PING"), "{out}");
}

#[test]
fn a_gateway_outside_the_subnet_is_refused() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ip route add default via 10.9.9.9");
    assert!(out.contains("invalid gateway"), "{out}");
    let out = lab.run_line(1, "ip route add default via 192.168.1.1");
    assert!(!out.contains("Error"), "{out}");
    assert_eq!(lab.snapshot(1)["config"]["gateway"], "192.168.1.1");
}

#[test]
fn pings_to_a_gateway_use_its_address_for_arp() {
    let mut lab = two_pcs();
    lab.run_line(1, "ip route add default via 192.168.1.11");
    let out = lab.run_line(1, "ping -c 1 8.8.8.8");
    // PC1 receives the echo but it is not addressed to PC1, so nothing comes back.
    assert!(out.contains("1 sent, 0 received"), "{out}");
    let arp = lab.snapshot(1)["arp"].clone();
    assert_eq!(arp[0]["ip"], "192.168.1.11");
}

#[test]
fn pcs_cabled_directly_need_a_cross_over() {
    let mut lab = Lab::new();
    lab.pc(1, "PC0", "192.168.1.10");
    lab.pc(2, "PC1", "192.168.1.11");
    let reply = lab.cable(1, (1, "eth0"), (2, "eth0"), "straight");
    assert_eq!(reply["up"], json!(false));
    let out = lab.run_line(1, "ping -c 1 192.168.1.11");
    assert!(out.contains("Network is down"), "{out}");

    lab.cmd(json!({"cmd": "disconnect", "link": 1}));
    let reply = lab.cable(2, (1, "eth0"), (2, "eth0"), "cross");
    assert_eq!(reply["up"], json!(true));
    let out = lab.run_line(1, "ping -c 1 192.168.1.11");
    assert!(out.contains("1 sent, 1 received"), "{out}");
}

#[test]
fn auto_picks_the_cable_that_works() {
    let mut lab = Lab::new();
    lab.pc(1, "PC0", "192.168.1.10");
    lab.pc(2, "PC1", "192.168.1.11");
    lab.pc(5, "PC2", "192.168.1.12");
    lab.switch(3, "Switch0");
    lab.switch(4, "Switch1");
    assert_eq!(
        lab.cable(1, (1, "eth0"), (3, "fa0/1"), "auto")["cable"],
        "straight"
    );
    assert_eq!(
        lab.cable(2, (2, "eth0"), (5, "eth0"), "auto")["cable"],
        "cross"
    );
    assert_eq!(
        lab.cable(3, (3, "g0/1"), (4, "g0/1"), "auto")["cable"],
        "cross"
    );
}

#[test]
fn a_port_takes_one_cable() {
    let mut lab = two_pcs();
    let reply = lab.try_cmd(json!({
        "cmd": "connect", "link": 9, "cable": "straight",
        "a": {"device": 2, "port": "eth0"}, "b": {"device": 3, "port": "fa0/5"}
    }));
    assert_eq!(reply["ok"], json!(false));
    assert!(
        reply["error"].as_str().unwrap().contains("already in use"),
        "{reply}"
    );
}

#[test]
fn mac_entries_age_out_after_five_minutes() {
    let mut lab = two_pcs();
    lab.run_line(1, "ping -c 1 192.168.1.11");
    assert_eq!(lab.snapshot(3)["mac_table"].as_array().unwrap().len(), 2);

    // The last timer of the ping fired about five seconds in, so count from there.
    let update = lab.net.advance(290_000_000.0, 1.0);
    lab.absorb(update);
    assert_eq!(lab.snapshot(3)["mac_table"].as_array().unwrap().len(), 2);

    let update = lab.net.advance(20_000_000.0, 1.0);
    lab.absorb(update);
    assert!(lab.snapshot(3)["mac_table"].as_array().unwrap().is_empty());
}

#[test]
fn arp_entries_expire_after_four_minutes() {
    let mut lab = two_pcs();
    lab.run_line(1, "ping -c 1 192.168.1.11");
    assert_eq!(lab.snapshot(1)["arp"].as_array().unwrap().len(), 1);
    let update = lab.net.advance(241_000_000.0, 1.0);
    lab.absorb(update);
    assert!(lab.snapshot(1)["arp"].as_array().unwrap().is_empty());
}

#[test]
fn removing_a_cable_clears_what_the_switch_learned_on_it() {
    let mut lab = two_pcs();
    lab.run_line(1, "ping -c 1 192.168.1.11");
    lab.cmd(json!({"cmd": "disconnect", "link": 2}));
    let rows = lab.snapshot(3)["mac_table"].clone();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["port"], "fa0/1");
}

#[test]
fn clearing_tables_from_the_panel() {
    let mut lab = two_pcs();
    lab.run_line(1, "ping -c 1 192.168.1.11");
    lab.cmd(json!({"cmd": "clear_mac_table", "device": 3}));
    lab.cmd(json!({"cmd": "clear_arp", "device": 1}));
    assert!(lab.snapshot(3)["mac_table"].as_array().unwrap().is_empty());
    assert!(lab.snapshot(1)["arp"].as_array().unwrap().is_empty());
}

#[test]
fn ip_addr_shows_the_interface() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ip addr");
    assert!(
        out.contains("eth0: <BROADCAST,MULTICAST,UP,LOWER_UP>"),
        "{out}"
    );
    assert!(out.contains("link/ether 00:01:4a:00:00:01"), "{out}");
    assert!(
        out.contains("inet 192.168.1.10/24 brd 192.168.1.255"),
        "{out}"
    );
}

#[test]
fn ip_addr_add_changes_the_address_and_tells_the_app() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ip addr add 10.0.0.5/30 dev eth0");
    assert!(!out.contains("Error"), "{out}");
    assert!(
        lab.events
            .iter()
            .any(|e| matches!(e, SimEvent::ConfigChanged { device: 1 }))
    );
    let config = lab.snapshot(1)["config"].clone();
    assert_eq!(config["ip"], "10.0.0.5");
    assert_eq!(config["mask"], "255.255.255.252");
    assert_eq!(config["prefix"], 30);

    let out = lab.run_line(1, "ip addr add nonsense dev eth0");
    assert!(out.contains("Error"), "{out}");
}

#[test]
fn arp_and_neigh_list_the_cache() {
    let mut lab = two_pcs();
    lab.run_line(1, "ping -c 1 192.168.1.11");
    let out = lab.run_line(1, "arp -a");
    assert!(
        out.contains("? (192.168.1.11) at 00:01:4a:00:00:02 [ether] on eth0"),
        "{out}"
    );
    let out = lab.run_line(1, "ip neigh");
    assert!(
        out.contains("192.168.1.11 dev eth0 lladdr 00:01:4a:00:00:02 REACHABLE"),
        "{out}"
    );
    lab.run_line(1, "arp -d 192.168.1.11");
    assert!(lab.run_line(1, "arp -a").trim_end().ends_with("pc0:~$"));
    assert!(!lab.run_line(1, "arp -a").contains("192.168.1.11"));
}

#[test]
fn ip_route_lists_connected_and_default_routes() {
    let mut lab = two_pcs();
    lab.run_line(1, "ip route add default via 192.168.1.1");
    let out = lab.run_line(1, "ip route");
    assert!(
        out.contains("192.168.1.0/24 dev eth0 proto kernel scope link src 192.168.1.10"),
        "{out}"
    );
    assert!(out.contains("default via 192.168.1.1 dev eth0"), "{out}");
    let snap = lab.snapshot(1);
    assert_eq!(snap["routes"][0]["via"], "none");
    assert_eq!(snap["routes"][1]["destination"], "default");
}

#[test]
fn unknown_commands_and_help() {
    let mut lab = two_pcs();
    assert!(
        lab.run_line(1, "frobnicate")
            .contains("bash: frobnicate: command not found")
    );
    assert!(lab.run_line(1, "help").contains("ping [-c N] ADDR"));
    assert!(lab.run_line(1, "").trim_end().ends_with("pc0:~$"));
    assert!(lab.run_line(1, "ping").contains("Usage: ping"));
    assert!(
        lab.run_line(1, "ping -c 0 1.1.1.1")
            .contains("bad number of packets")
    );
    // No DNS server is set on this PC, so a name cannot be looked up.
    assert!(
        lab.run_line(1, "ping example.com")
            .contains("Temporary failure in name resolution")
    );
    assert!(
        lab.run_line(1, "ping not_a_name!")
            .contains("Name or service not known")
    );
}

#[test]
fn pinging_yourself_answers_at_once() {
    let mut lab = two_pcs();
    let out = lab.run_line(1, "ping -c 2 192.168.1.10");
    assert!(out.contains("2 sent, 2 received"), "{out}");
    assert!(out.contains("time=0.0 ms"), "{out}");
    assert_eq!(lab.transits(Proto::Icmp), 0);
}

#[test]
fn ctrl_c_stops_a_running_ping() {
    let mut lab = two_pcs();
    lab.cmd(json!({"cmd": "terminal", "device": 1, "line": "ping -c 100 192.168.1.11"}));
    // Play eight seconds of wall-clock time with every simulated microsecond taking
    // 1000 to play, so about one echo round trip is visible every two seconds.
    for _ in 0..80 {
        let update = lab.net.advance(100_000.0, 1000.0);
        lab.absorb(update);
    }
    assert!(lab.output.contains("64 bytes from"), "{}", lab.output);
    assert!(
        !lab.output.contains("sent,"),
        "still running: {}",
        lab.output
    );

    // A new command is ignored while the ping runs.
    lab.cmd(json!({"cmd": "terminal", "device": 1, "line": "ip addr"}));
    assert!(!lab.output.contains("link/ether"));

    lab.cmd(json!({"cmd": "interrupt", "device": 1}));
    let update = lab.net.take_update();
    lab.absorb(update);
    assert!(lab.output.contains("^C"), "{}", lab.output);
    assert!(lab.output.contains("received, "), "{}", lab.output);
    assert!(lab.output.trim_end().ends_with("pc0:~$"));
}

#[test]
fn pdus_succeed_and_fail() {
    let mut lab = two_pcs();
    lab.pc(4, "PC2", ""); // no address
    lab.cmd(json!({"cmd": "add_device", "id": 5, "kind": "pc", "name": "Lonely"}));
    lab.cable(3, (4, "eth0"), (3, "fa0/3"), "straight");

    let ok = lab.cmd(json!({"cmd": "send_pdu", "src": 1, "dst": 2}))["pdu"]
        .as_u64()
        .unwrap() as u32;
    lab.settle();
    assert!(
        lab.pdus.contains(&(ok, PduStatus::Successful)),
        "{:?}",
        lab.pdus
    );

    // Destination has no address.
    let no_addr = lab.cmd(json!({"cmd": "send_pdu", "src": 1, "dst": 4}))["pdu"]
        .as_u64()
        .unwrap() as u32;
    lab.settle();
    assert!(
        lab.pdus.contains(&(no_addr, PduStatus::Failed)),
        "{:?}",
        lab.pdus
    );

    // Destination exists but its cable was pulled.
    lab.cmd(json!({"cmd": "disconnect", "link": 2}));
    let cut = lab.cmd(json!({"cmd": "send_pdu", "src": 1, "dst": 2}))["pdu"]
        .as_u64()
        .unwrap() as u32;
    lab.settle();
    assert!(
        lab.pdus.contains(&(cut, PduStatus::Failed)),
        "{:?}",
        lab.pdus
    );

    lab.cmd(json!({"cmd": "clear_pdus"}));
    let update = lab.net.take_update();
    lab.absorb(update);
    assert!(lab.pdus.is_empty());
}

#[test]
fn a_loop_of_switches_does_not_run_forever() {
    let mut lab = Lab::new();
    lab.pc(1, "PC0", "192.168.1.10");
    lab.switch(2, "S0");
    lab.switch(3, "S1");
    lab.switch(4, "S2");
    lab.cable(1, (1, "eth0"), (2, "fa0/1"), "straight");
    lab.cable(2, (2, "g0/1"), (3, "g0/1"), "cross");
    lab.cable(3, (3, "g0/2"), (4, "g0/1"), "cross");
    lab.cable(4, (4, "g0/2"), (2, "g0/2"), "cross");
    let out = lab.run_line(1, "ping -c 1 192.168.1.50");
    assert!(out.contains("1 sent"), "{out}");
    assert!(
        lab.events
            .iter()
            .any(|e| matches!(e, SimEvent::Notice { text, .. } if text.contains("loop"))),
        "expected a loop notice"
    );
}

#[test]
fn removing_a_device_removes_its_cables() {
    let mut lab = two_pcs();
    lab.cmd(json!({"cmd": "remove_device", "id": 3}));
    let out = lab.run_line(1, "ping -c 1 192.168.1.11");
    assert!(out.contains("Network is down"), "{out}");
    // The ports are free again.
    lab.switch(6, "Switch1");
    lab.cable(5, (1, "eth0"), (6, "fa0/1"), "straight");
}

#[test]
fn commands_in_the_wrong_order_fail_cleanly() {
    let mut lab = Lab::new();
    let reply = lab.try_cmd(json!({"cmd": "terminal", "device": 7, "line": "ip addr"}));
    assert_eq!(reply["ok"], json!(false));
    let reply = lab.try_cmd(json!({"cmd": "no_such_command"}));
    assert_eq!(reply["ok"], json!(false));
    let reply = lab.try_cmd(json!({"cmd": "set_ip", "device": 1, "ip": "300.1.1.1", "mask": "", "gateway": "", "dns": ""}));
    assert_eq!(reply["ok"], json!(false));
}

#[test]
fn a_bad_mask_is_refused() {
    let mut lab = two_pcs();
    let reply = lab.try_cmd(json!({
        "cmd": "set_ip", "device": 1, "ip": "10.0.0.1", "mask": "255.0.255.0", "gateway": "", "dns": ""
    }));
    assert_eq!(reply["ok"], json!(false));
    // No mask given: the classful default is used.
    let reply = lab.cmd(json!({"cmd": "set_ip", "device": 1, "ip": "10.0.0.1", "mask": "", "gateway": "", "dns": ""}));
    assert_eq!(reply["snapshot"]["config"]["mask"], "255.0.0.0");
}

#[test]
fn command_type_is_public() {
    // The wasm crate and tests both build commands from JSON, so the enum must stay deserialisable.
    let cmd: Command = serde_json::from_value(json!({"cmd": "reset"})).unwrap();
    let mut net = Network::new();
    assert!(net.apply(cmd).is_ok());
}
