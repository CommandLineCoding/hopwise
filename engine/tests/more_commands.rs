//! Router and switch commands from lab sheets that came after the first set: descriptions,
//! traceroute, routes out of a port, OSPF options, a switch address, DHCP and NAT on a router.

use hopwise_engine::Network;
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

fn pc(net: &mut Network, id: u32, name: &str, ip: &str, gw: &str) {
    add(net, id, "pc", name);
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": gw, "dns": ""}),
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

/// Types one line at a device and returns what the terminal printed in the next three seconds.
fn cli(net: &mut Network, device: u32, line: &str) -> String {
    cli_for(net, device, line, 3_000_000)
}

/// The same, for a command that takes longer, such as a ping or a traceroute.
fn cli_long(net: &mut Network, device: u32, line: &str) -> String {
    cli_for(net, device, line, 30_000_000)
}

fn cli_for(net: &mut Network, device: u32, line: &str, us: u64) -> String {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": line}),
    );
    let update = net.run_for(us);
    update
        .terminal
        .iter()
        .filter(|t| t.device == device)
        .map(|t| t.text.clone())
        .collect()
}

fn lines(net: &mut Network, device: u32, script: &[&str]) -> String {
    script.iter().map(|l| cli(net, device, l)).collect()
}

fn snapshot(net: &mut Network, device: u32) -> Value {
    cmd(net, json!({"cmd": "snapshot", "device": device}))["snapshot"].clone()
}

fn config_lines(net: &mut Network, device: u32) -> Vec<String> {
    serde_json::from_value(snapshot(net, device)["config_lines"].clone()).unwrap()
}

/// Opens a copy of the device in a new network the way a saved lab does: the lines go back in.
fn restore(kind: &str, saved: &[String]) -> (Network, String) {
    let mut net = Network::new();
    add(&mut net, 1, kind, "D1");
    cmd(
        &mut net,
        json!({"cmd": "set_config_lines", "device": 1, "lines": saved}),
    );
    let printed: String = net
        .run_for(1_000_000)
        .terminal
        .iter()
        .map(|t| t.text.clone())
        .collect();
    (net, printed)
}

// Descriptions

#[test]
fn a_router_interface_keeps_a_description_of_several_words() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(
        &mut net,
        1,
        &[
            "enable",
            "configure terminal",
            "interface g0/1",
            "description Link to R2 over the lab bench",
        ],
    );
    let run = lines(&mut net, 1, &["end", "show running-config"]);
    assert!(
        run.contains(
            "interface GigabitEthernet0/1\r\n description Link to R2 over the lab bench\r\n"
        ),
        "{run}"
    );
    let shown = cli(&mut net, 1, "show interfaces g0/1");
    assert!(
        shown.contains("Description: Link to R2 over the lab bench"),
        "{shown}"
    );

    lines(
        &mut net,
        1,
        &[
            "configure terminal",
            "interface g0/1",
            "no description",
            "end",
        ],
    );
    let run = cli(&mut net, 1, "show running-config");
    assert!(!run.contains("description"), "{run}");
}

#[test]
fn a_router_description_is_kept_with_the_lab_and_comes_back_silently() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(
        &mut net,
        1,
        &["en", "conf t", "int g0/0", "desc To the office LAN", "end"],
    );
    let saved = config_lines(&mut net, 1);
    assert_eq!(
        saved,
        vec!["interface g0/0", " description To the office LAN", "exit"]
    );

    let (mut copy, printed) = restore("router", &saved);
    assert_eq!(printed, "", "nothing is printed when a lab opens");
    assert_eq!(config_lines(&mut copy, 1), saved);
    // The prompt is where it was, in user mode.
    let prompt = cmd(&mut copy, json!({"cmd": "prompt", "device": 1}))["prompt"].clone();
    assert_eq!(prompt, json!("D1> "));
}

#[test]
fn kept_lines_cannot_leave_configuration_mode() {
    let saved: Vec<String> = ["end", "interface g0/0", "description never", "exit"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let (mut copy, _) = restore("router", &saved);
    assert!(config_lines(&mut copy, 1).is_empty());
}

#[test]
fn a_switch_port_keeps_a_description() {
    let mut net = Network::new();
    add(&mut net, 1, "switch", "S1");
    lines(
        &mut net,
        1,
        &[
            "enable",
            "configure terminal",
            "interface fa0/3",
            "description Printer in room 12",
            "end",
        ],
    );
    let run = cli(&mut net, 1, "show running-config");
    assert!(
        run.contains("interface FastEthernet0/3\r\n description Printer in room 12\r\n"),
        "{run}"
    );
    let table = cli(&mut net, 1, "show interfaces description");
    assert!(table.contains("Printer in room 12"), "{table}");

    let saved = config_lines(&mut net, 1);
    let (mut copy, printed) = restore("switch", &saved);
    assert_eq!(printed, "");
    assert_eq!(config_lines(&mut copy, 1), saved);
}

#[test]
fn a_description_set_on_a_range_goes_on_every_port() {
    let mut net = Network::new();
    add(&mut net, 1, "switch", "S1");
    lines(
        &mut net,
        1,
        &[
            "en",
            "conf t",
            "interface range fa0/1 - 2",
            "description Lab PCs",
            "end",
        ],
    );
    let table = cli(&mut net, 1, "show interfaces description");
    assert_eq!(table.matches("Lab PCs").count(), 2, "{table}");
}

#[test]
fn tab_and_help_know_description() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(&mut net, 1, &["en", "conf t", "int g0/0"]);
    let help = cli(&mut net, 1, "desc?");
    assert!(help.contains("description"), "{help}");
    let options = cmd(
        &mut net,
        json!({"cmd": "complete", "device": 1, "line": "des"}),
    )["options"]
        .clone();
    assert_eq!(options, json!(["description"]));
    let _ = pc;
    let _ = wire;
}

#[test]
fn kept_lines_replace_what_was_set_before() {
    let mut net = Network::new();
    add(&mut net, 1, "router", "R1");
    lines(
        &mut net,
        1,
        &["en", "conf t", "int g0/0", "desc Old text", "end"],
    );
    // Undo to a lab with no lines: the description goes.
    cmd(
        &mut net,
        json!({"cmd": "set_config_lines", "device": 1, "lines": []}),
    );
    assert!(config_lines(&mut net, 1).is_empty());
}

// Traceroute

/// PC0 (1) - R1 (3) g0/0 | g0/1 - g0/0 R2 (4) g0/1 - PC1 (2).
/// 192.168.1.0/24, 10.0.0.0/30, 192.168.3.0/24. Neither router has a route yet.
fn two_routers() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.3.10", "192.168.3.1");
    add(&mut net, 3, "router", "R1");
    add(&mut net, 4, "router", "R2");
    wire(&mut net, 1, (1, "eth0"), (3, "g0/0"));
    wire(&mut net, 2, (3, "g0/1"), (4, "g0/0"));
    wire(&mut net, 3, (4, "g0/1"), (2, "eth0"));
    lines(
        &mut net,
        3,
        &[
            "en",
            "conf t",
            "int g0/0",
            "ip add 192.168.1.1 255.255.255.0",
            "int g0/1",
            "ip add 10.0.0.1 255.255.255.252",
            "end",
        ],
    );
    lines(
        &mut net,
        4,
        &[
            "en",
            "conf t",
            "int g0/0",
            "ip add 10.0.0.2 255.255.255.252",
            "int g0/1",
            "ip add 192.168.3.1 255.255.255.0",
            "end",
        ],
    );
    net
}

#[test]
fn traceroute_from_a_router_names_each_hop() {
    let mut net = two_routers();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip route 192.168.3.0 255.255.255.0 10.0.0.2",
            "end",
        ],
    );
    let out = cli_long(&mut net, 3, "traceroute 192.168.3.10");
    assert!(out.contains("Tracing the route to 192.168.3.10"), "{out}");
    assert!(out.contains("  1 10.0.0.2 "), "{out}");
    assert!(out.contains("  2 192.168.3.10 "), "{out}");
    assert_eq!(out.matches("msec").count(), 6, "three probes a hop: {out}");
    assert!(out.ends_with("R1# "), "the prompt comes back: {out}");
}

#[test]
fn traceroute_shows_where_the_route_ends() {
    let mut net = two_routers();
    // R1 sends the probes on, and R2 has no route to the network.
    lines(
        &mut net,
        3,
        &["conf t", "ip route 172.16.0.0 255.255.0.0 10.0.0.2", "end"],
    );
    let out = cli_long(&mut net, 3, "traceroute 172.16.0.5");
    // The TTL runs out at R2 first, so R2 is hop 1. With a TTL of 2 it gets as far as the lookup.
    assert!(out.contains("  1 10.0.0.2 "), "{out}");
    assert!(out.contains("  2 10.0.0.2 !N !N !N"), "{out}");
    assert!(out.ends_with("R1# "), "{out}");
}

#[test]
fn traceroute_with_no_route_says_so_at_once() {
    let mut net = two_routers();
    let out = cli_long(&mut net, 3, "traceroute 172.16.0.5");
    assert!(out.contains("no route to 172.16.0.5"), "{out}");
}

#[test]
fn traceroute_to_a_silent_address_prints_stars_and_ctrl_c_stops_it() {
    let mut net = two_routers();
    lines(
        &mut net,
        3,
        &["conf t", "ip route 0.0.0.0 0.0.0.0 10.0.0.2", "end"],
    );
    // R2 answers hop 1. Hop 2 goes to 192.168.3.99, which nobody has, so R2 says the host is unreachable after ARP.
    let out = cli_long(&mut net, 3, "traceroute 192.168.3.99");
    assert!(out.contains("  1 10.0.0.2 "), "{out}");
    assert!(out.contains("!H"), "{out}");
    // A trace that is still running stops on Ctrl+C.
    lines(&mut net, 4, &["conf t", "int g0/0", "shutdown", "end"]);
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 3, "line": "traceroute 192.168.3.10"}),
    );
    net.run_for(5_000_000);
    cmd(&mut net, json!({"cmd": "interrupt", "device": 3}));
    let after = cli(&mut net, 3, "show version");
    assert!(
        after.contains("Hopwise router"),
        "the prompt takes commands again: {after}"
    );
}

// Static routes out of an interface

/// PC0 (1) - R1 (3) s0/0 = s0/0 R2 (4) - PC1 (2). 192.168.1.0/24, 10.0.0.0/30 on the serial line, 192.168.3.0/24.
fn serial_pair() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.3.10", "192.168.3.1");
    for (id, name) in [(3, "R1"), (4, "R2")] {
        cmd(
            &mut net,
            json!({"cmd": "add_device", "id": id, "kind": "router", "name": name, "ports": 2, "serial": 1}),
        );
    }
    wire(&mut net, 1, (1, "eth0"), (3, "g0/0"));
    cmd(
        &mut net,
        json!({"cmd": "connect", "link": 2, "cable": "serial", "a": {"device": 3, "port": "s0/0"}, "b": {"device": 4, "port": "s0/0"}}),
    );
    wire(&mut net, 3, (4, "g0/0"), (2, "eth0"));
    for (id, lan, wan) in [
        (3, "192.168.1.1", "10.0.0.1"),
        (4, "192.168.3.1", "10.0.0.2"),
    ] {
        let lan = format!("ip add {lan} 255.255.255.0");
        let wan = format!("ip add {wan} 255.255.255.252");
        lines(
            &mut net,
            id,
            &["en", "conf t", "int g0/0", &lan, "int s0/0", &wan, "end"],
        );
    }
    net
}

#[test]
fn a_static_route_can_name_the_serial_interface_to_leave_by() {
    let mut net = serial_pair();
    lines(
        &mut net,
        3,
        &["conf t", "ip route 192.168.3.0 255.255.255.0 s0/0", "end"],
    );
    lines(
        &mut net,
        4,
        &[
            "conf t",
            "ip route 192.168.1.0 255.255.255.0 serial0/0",
            "end",
        ],
    );
    let table = cli(&mut net, 3, "show ip route");
    assert!(
        table.contains("S    192.168.3.0/24 is directly connected, Serial0/0"),
        "{table}"
    );
    let run = cli(&mut net, 3, "show running-config");
    assert!(
        run.contains("ip route 192.168.3.0 255.255.255.0 Serial0/0"),
        "{run}"
    );
    let out = cli_long(&mut net, 1, "ping -c 2 192.168.3.10");
    assert!(out.contains("2 received"), "{out}");

    // Kept with the lab, and not among the next-hop routes the Config tab edits.
    assert_eq!(
        config_lines(&mut net, 3),
        vec!["ip route 192.168.3.0 255.255.255.0 s0/0"]
    );
    assert_eq!(snapshot(&mut net, 3)["static_routes"], json!([]));

    lines(
        &mut net,
        3,
        &[
            "conf t",
            "no ip route 192.168.3.0 255.255.255.0 s0/0",
            "end",
        ],
    );
    assert!(config_lines(&mut net, 3).is_empty());
}

#[test]
fn a_static_route_out_of_an_ethernet_port_says_what_it_needs() {
    let mut net = two_routers();
    let out = lines(
        &mut net,
        3,
        &["conf t", "ip route 192.168.3.0 255.255.255.0 g0/1"],
    );
    assert!(out.contains("proxy ARP"), "{out}");
}

// OSPF options

/// The two routers run OSPF on every network.
fn ospf_pair() -> Network {
    let mut net = two_routers();
    for id in [3, 4] {
        lines(
            &mut net,
            id,
            &[
                "conf t",
                "router ospf 1",
                "network 192.168.0.0 0.0.255.255 area 0",
                "network 10.0.0.0 0.0.0.3 area 0",
                "end",
            ],
        );
    }
    net.run_for(5_000_000);
    net
}

#[test]
fn router_id_names_the_router_to_its_neighbours() {
    let mut net = ospf_pair();
    lines(
        &mut net,
        3,
        &["conf t", "router ospf 1", "router-id 1.1.1.1", "end"],
    );
    net.run_for(60_000_000);
    let table = cli(&mut net, 4, "show ip ospf neighbor");
    assert!(table.contains("1.1.1.1"), "{table}");
    let route = cli(&mut net, 4, "show ip route");
    assert!(route.contains("192.168.1.0/24"), "{route}");
    let run = cli(&mut net, 3, "show running-config");
    assert!(
        run.contains("router ospf 1\r\n router-id 1.1.1.1\r\n"),
        "{run}"
    );
}

#[test]
fn a_passive_interface_announces_its_network_and_makes_no_neighbour() {
    let mut net = ospf_pair();
    lines(
        &mut net,
        3,
        &["conf t", "router ospf 1", "passive-interface g0/0", "end"],
    );
    net.run_for(60_000_000);
    // The LAN of R1 is still announced to R2.
    let route = cli(&mut net, 4, "show ip route");
    assert!(route.contains("O    192.168.1.0/24"), "{route}");
    // A passive link to R2 ends the adjacency.
    lines(
        &mut net,
        3,
        &["conf t", "router ospf 1", "passive-interface g0/1", "end"],
    );
    net.run_for(60_000_000);
    let table = cli(&mut net, 3, "show ip ospf neighbor");
    assert!(!table.contains("10.0.0.2"), "{table}");
    let route = cli(&mut net, 4, "show ip route");
    assert!(!route.contains("192.168.1.0/24"), "{route}");
}

#[test]
fn ip_ospf_cost_changes_the_cost_of_a_route() {
    let mut net = ospf_pair();
    let before = cli(&mut net, 4, "show ip route");
    assert!(before.contains("192.168.1.0/24 [110/2]"), "{before}");
    lines(
        &mut net,
        3,
        &["conf t", "int g0/0", "ip ospf cost 50", "end"],
    );
    net.run_for(5_000_000);
    let after = cli(&mut net, 4, "show ip route");
    assert!(after.contains("192.168.1.0/24 [110/51]"), "{after}");
    let run = cli(&mut net, 3, "show running-config");
    assert!(run.contains(" ip ospf cost 50\r\n"), "{run}");
}

#[test]
fn default_information_originate_hands_the_default_route_on() {
    let mut net = ospf_pair();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip route 0.0.0.0 0.0.0.0 192.168.1.10",
            "router ospf 1",
            "default-information originate",
            "end",
        ],
    );
    net.run_for(5_000_000);
    let route = cli(&mut net, 4, "show ip route");
    assert!(route.contains("O*   0.0.0.0/0"), "{route}");
    assert!(
        route.contains("Gateway of last resort is 10.0.0.1"),
        "{route}"
    );
    // Without a default route of its own, R1 has nothing to hand on.
    lines(
        &mut net,
        3,
        &["conf t", "no ip route 0.0.0.0 0.0.0.0 192.168.1.10", "end"],
    );
    net.run_for(5_000_000);
    let route = cli(&mut net, 4, "show ip route");
    assert!(!route.contains("0.0.0.0/0"), "{route}");
}

#[test]
fn ospf_options_are_kept_with_the_lab() {
    let mut net = ospf_pair();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "int g0/1",
            "ip ospf cost 7",
            "exit",
            "router ospf 1",
            "router-id 1.1.1.1",
            "passive-interface g0/0",
            "default-information originate",
            "end",
        ],
    );
    let saved = config_lines(&mut net, 3);
    assert_eq!(
        saved,
        vec![
            "interface g0/1",
            " ip ospf cost 7",
            "exit",
            "router ospf 1",
            " router-id 1.1.1.1",
            " passive-interface g0/0",
            " default-information originate",
            "exit",
        ]
    );
    // Typed back in, they give the same lines, and nothing is lost.
    cmd(
        &mut net,
        json!({"cmd": "set_config_lines", "device": 3, "lines": saved}),
    );
    assert_eq!(config_lines(&mut net, 3), saved);
}

// The address of a switch

/// PC0 (1) - S1 (5) fa0/1, S1 fa0/2 - R1 (3) g0/0 192.168.1.1, R1 g0/1 192.168.3.1 - PC1 (2).
fn switch_lab() -> Network {
    let mut net = Network::new();
    pc(&mut net, 1, "PC0", "192.168.1.10", "192.168.1.1");
    pc(&mut net, 2, "PC1", "192.168.3.10", "192.168.3.1");
    add(&mut net, 3, "router", "R1");
    add(&mut net, 5, "switch", "S1");
    wire(&mut net, 1, (1, "eth0"), (5, "fa0/1"));
    wire(&mut net, 2, (5, "fa0/2"), (3, "g0/0"));
    wire(&mut net, 3, (3, "g0/1"), (2, "eth0"));
    lines(
        &mut net,
        3,
        &[
            "en",
            "conf t",
            "int g0/0",
            "ip add 192.168.1.1 255.255.255.0",
            "int g0/1",
            "ip add 192.168.3.1 255.255.255.0",
            "end",
        ],
    );
    net
}

fn give_switch_address(net: &mut Network) -> String {
    lines(
        net,
        5,
        &[
            "enable",
            "configure terminal",
            "interface vlan 1",
            "ip address 192.168.1.2 255.255.255.0",
            "no shutdown",
            "exit",
            "ip default-gateway 192.168.1.1",
            "end",
        ],
    )
}

#[test]
fn a_switch_with_an_address_answers_a_ping() {
    let mut net = switch_lab();
    // Before it has an address, nothing answers.
    let out = cli_long(&mut net, 1, "ping -c 1 192.168.1.2");
    assert!(out.contains("0 received"), "{out}");
    let typed = give_switch_address(&mut net);
    assert!(
        typed.contains("Interface Vlan1, changed state to up"),
        "{typed}"
    );
    let out = cli_long(&mut net, 1, "ping -c 2 192.168.1.2");
    assert!(out.contains("2 received"), "{out}");
    let brief = cli(&mut net, 5, "show ip interface brief");
    assert!(
        brief.contains("Vlan1                  192.168.1.2"),
        "{brief}"
    );
    assert!(brief.lines().next().is_some());
}

#[test]
fn a_switch_pings_its_network_and_through_its_gateway() {
    let mut net = switch_lab();
    give_switch_address(&mut net);
    let out = cli_long(&mut net, 5, "ping 192.168.1.10");
    assert!(out.contains("Success rate is"), "{out}");
    assert!(out.contains("!!!!"), "{out}");
    assert!(out.ends_with("S1# "), "{out}");
    let out = cli_long(&mut net, 5, "ping 192.168.3.10");
    assert!(out.contains("!!!!"), "through the gateway: {out}");
    // Without a gateway, another network cannot be reached.
    lines(&mut net, 5, &["conf t", "no ip default-gateway", "end"]);
    let out = cli_long(&mut net, 5, "ping 192.168.3.10");
    assert!(out.contains("Success rate is 0 percent"), "{out}");
}

#[test]
fn the_switch_address_starts_shut_down_as_on_ios() {
    let mut net = switch_lab();
    lines(
        &mut net,
        5,
        &[
            "en",
            "conf t",
            "int vlan 1",
            "ip address 192.168.1.2 255.255.255.0",
            "end",
        ],
    );
    let out = cli_long(&mut net, 1, "ping -c 1 192.168.1.2");
    assert!(out.contains("0 received"), "{out}");
    let other = lines(&mut net, 5, &["conf t", "interface vlan 10"]);
    assert!(other.contains("VLAN 1 only"), "{other}");
}

#[test]
fn the_switch_address_is_kept_with_the_lab() {
    let mut net = switch_lab();
    give_switch_address(&mut net);
    let run = cli(&mut net, 5, "show running-config");
    assert!(
        run.contains("interface Vlan1\r\n ip address 192.168.1.2 255.255.255.0\r\nip default-gateway 192.168.1.1\r\n"),
        "{run}"
    );
    let saved = config_lines(&mut net, 5);
    assert_eq!(
        saved,
        vec![
            "interface vlan 1",
            " ip address 192.168.1.2 255.255.255.0",
            " no shutdown",
            "exit",
            "ip default-gateway 192.168.1.1",
        ]
    );
    let (mut copy, printed) = restore("switch", &saved);
    assert_eq!(printed, "");
    assert_eq!(config_lines(&mut copy, 1), saved);
}

// DHCP on a router

fn use_dhcp(net: &mut Network, id: u32) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
}

fn pc_config(net: &mut Network, id: u32) -> Value {
    snapshot(net, id)["config"].clone()
}

/// PC0 (1) and PC2 (6) on S1 (5), which goes to R1 (3) g0/0 192.168.1.1. R1 hands out addresses.
fn dhcp_lab() -> Network {
    let mut net = switch_lab();
    add(&mut net, 6, "pc", "PC2");
    wire(&mut net, 4, (6, "eth0"), (5, "fa0/3"));
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip dhcp excluded-address 192.168.1.1 192.168.1.10",
            "ip dhcp pool OFFICE",
            "network 192.168.1.0 255.255.255.0",
            "default-router 192.168.1.1",
            "dns-server 192.168.3.10",
            "end",
        ],
    );
    net
}

#[test]
fn a_router_pool_hands_out_addresses_and_skips_the_excluded_ones() {
    let mut net = dhcp_lab();
    use_dhcp(&mut net, 1);
    net.run_for(10_000_000);
    use_dhcp(&mut net, 6);
    net.run_for(10_000_000);
    let first = pc_config(&mut net, 1);
    assert_eq!(first["ip"], json!("192.168.1.11"), "{first}");
    assert_eq!(first["mask"], json!("255.255.255.0"));
    assert_eq!(first["gateway"], json!("192.168.1.1"));
    assert_eq!(first["dns"], json!("192.168.3.10"));
    assert_eq!(first["dhcp_state"], json!("bound"));
    assert_eq!(pc_config(&mut net, 6)["ip"], json!("192.168.1.12"));
    let table = cli(&mut net, 3, "show ip dhcp binding");
    assert!(table.contains("192.168.1.11"), "{table}");
    assert!(table.contains("192.168.1.12"), "{table}");
    // The address works: PC0 reaches the other network through the gateway it was given.
    let out = cli_long(&mut net, 1, "ping -c 1 192.168.3.10");
    assert!(out.contains("1 received"), "{out}");
}

#[test]
fn a_router_with_no_pool_for_the_network_gives_nothing() {
    let mut net = dhcp_lab();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip dhcp pool OFFICE",
            "network 10.9.0.0 255.255.0.0",
            "end",
        ],
    );
    use_dhcp(&mut net, 1);
    net.run_for(20_000_000);
    assert_ne!(pc_config(&mut net, 1)["dhcp_state"], json!("bound"));
}

#[test]
fn router_pools_are_kept_with_the_lab_and_leases_survive_a_reload() {
    let mut net = dhcp_lab();
    use_dhcp(&mut net, 1);
    net.run_for(10_000_000);
    let saved = config_lines(&mut net, 3);
    assert_eq!(
        saved,
        vec![
            "ip dhcp excluded-address 192.168.1.1 192.168.1.10",
            "ip dhcp pool OFFICE",
            " network 192.168.1.0 255.255.255.0",
            " default-router 192.168.1.1",
            " dns-server 192.168.3.10",
            "exit",
        ]
    );
    let run = cli(&mut net, 3, "show running-config");
    assert!(
        run.contains("ip dhcp pool OFFICE\r\n network 192.168.1.0 255.255.255.0\r\n"),
        "{run}"
    );
    cmd(
        &mut net,
        json!({"cmd": "set_config_lines", "device": 3, "lines": saved}),
    );
    let table = cli(&mut net, 3, "show ip dhcp binding");
    assert!(table.contains("192.168.1.11"), "{table}");
    let (mut copy, printed) = restore("router", &saved);
    assert_eq!(printed, "");
    assert_eq!(config_lines(&mut copy, 1), saved);
}

// NAT on a router

/// R1 is the edge: g0/0 inside with PC0, g0/1 outside towards R2, which has no route back to 192.168.1.0.
fn nat_lab() -> Network {
    let mut net = two_routers();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "ip route 0.0.0.0 0.0.0.0 10.0.0.2",
            "int g0/0",
            "ip nat inside",
            "int g0/1",
            "ip nat outside",
            "end",
        ],
    );
    net
}

#[test]
fn without_nat_the_far_side_cannot_answer_a_private_address() {
    let mut net = two_routers();
    lines(
        &mut net,
        3,
        &["conf t", "ip route 0.0.0.0 0.0.0.0 10.0.0.2", "end"],
    );
    let out = cli_long(&mut net, 1, "ping -c 1 192.168.3.10");
    assert!(out.contains("0 received"), "{out}");
}

#[test]
fn overload_shares_the_outside_address() {
    let mut net = nat_lab();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "access-list 1 permit 192.168.1.0 0.0.0.255",
            "ip nat inside source list 1 interface g0/1 overload",
            "end",
        ],
    );
    let out = cli_long(&mut net, 1, "ping -c 2 192.168.3.10");
    assert!(out.contains("2 received"), "{out}");
    let table = cli(&mut net, 3, "show ip nat translations");
    assert!(table.contains("icmp 10.0.0.1:"), "{table}");
    assert!(table.contains("192.168.1.10:"), "{table}");
    let run = cli(&mut net, 3, "show running-config");
    assert!(run.contains(" ip nat inside\r\n"), "{run}");
    assert!(
        run.contains("ip nat inside source list 1 interface GigabitEthernet0/1 overload")
            || run.contains("ip nat inside source list 1 interface g0/1 overload"),
        "{run}"
    );
    cli(&mut net, 3, "clear ip nat translation *");
    let table = cli(&mut net, 3, "show ip nat translations");
    assert!(!table.contains("icmp"), "{table}");
}

#[test]
fn a_host_the_list_does_not_permit_keeps_its_address() {
    let mut net = nat_lab();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "access-list 1 permit 192.168.1.200 0.0.0.0",
            "ip nat inside source list 1 interface g0/1 overload",
            "end",
        ],
    );
    let out = cli_long(&mut net, 1, "ping -c 1 192.168.3.10");
    assert!(out.contains("0 received"), "{out}");
}

#[test]
fn static_nat_gives_an_inside_host_a_public_address_both_ways() {
    let mut net = nat_lab();
    // A /29 between the routers leaves room for a public address of PC0 on the outside cable.
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "int g0/1",
            "ip add 10.0.0.1 255.255.255.248",
            "exit",
            "ip nat inside source static 192.168.1.10 10.0.0.5",
            "end",
        ],
    );
    lines(
        &mut net,
        4,
        &[
            "conf t",
            "int g0/0",
            "ip add 10.0.0.2 255.255.255.248",
            "end",
        ],
    );
    // From outside, the public address reaches PC0: R1 answers ARP for it.
    let out = cli_long(&mut net, 2, "ping -c 2 10.0.0.5");
    assert!(out.contains("2 received"), "{out}");
    // From inside, PC0 leaves as 10.0.0.5.
    let out = cli_long(&mut net, 1, "ping -c 1 192.168.3.10");
    assert!(out.contains("1 received"), "{out}");
    let table = cli(&mut net, 3, "show ip nat translations");
    assert!(table.contains("10.0.0.5"), "{table}");
}

#[test]
fn nat_settings_are_kept_with_the_lab() {
    let mut net = nat_lab();
    lines(
        &mut net,
        3,
        &[
            "conf t",
            "access-list 1 permit 192.168.1.0 0.0.0.255",
            "ip nat inside source list 1 interface g0/1 overload",
            "ip nat inside source static 192.168.1.20 10.0.0.6",
            "end",
        ],
    );
    let saved = config_lines(&mut net, 3);
    assert_eq!(
        saved,
        vec![
            "interface g0/0",
            " ip nat inside",
            "exit",
            "interface g0/1",
            " ip nat outside",
            "exit",
            "ip nat inside source static 192.168.1.20 10.0.0.6",
            "ip nat inside source list 1 interface g0/1 overload",
        ]
    );
    cmd(
        &mut net,
        json!({"cmd": "set_config_lines", "device": 3, "lines": saved}),
    );
    assert_eq!(config_lines(&mut net, 3), saved);
    // The access list is saved with the other lists, so it is not among the lines.
    let out = cli_long(&mut net, 1, "ping -c 1 192.168.3.10");
    assert!(out.contains("1 received"), "{out}");
}
