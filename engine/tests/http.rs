//! Web requests: TCP handshakes, a web server on a Server, curl, the Browser tab, and NAT.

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

fn set_ip(net: &mut Network, id: u32, ip: &str, gateway: &str, dns: &str) {
    cmd(
        net,
        json!({"cmd": "set_ip", "device": id, "ip": ip, "mask": "255.255.255.0", "gateway": gateway, "dns": dns}),
    );
}

fn web(net: &mut Network, server: u32, enabled: bool, page: &str) {
    cmd(
        net,
        json!({"cmd": "set_services", "device": server, "dhcp_enabled": false, "dhcp_first": "", "dhcp_size": 50,
               "dns_enabled": true, "dns_records": [{"name": "www.lab.local", "ip": "192.168.1.2"}],
               "http_enabled": enabled, "http_page": page}),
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

/// PC0 (1) at .10 and Server0 (4) at .2 on Switch0 (3). The server is the DNS server of PC0.
fn lab() -> Network {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 3, "switch", "Switch0");
    add(&mut net, 4, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (3, "fa0/1"));
    wire(&mut net, 2, (4, "eth0"), (3, "fa0/2"));
    set_ip(&mut net, 1, "192.168.1.10", "", "192.168.1.2");
    set_ip(&mut net, 4, "192.168.1.2", "", "");
    web(&mut net, 4, true, "Hello from the lab server");
    net
}

fn summaries(net: &mut Network, device: u32, link: u32, line: &str) -> Vec<String> {
    cmd(
        net,
        json!({"cmd": "terminal", "device": device, "line": line}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "transit" && e["link"] == json!(link))
        .filter_map(|e| e["summary"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn curl_fetches_the_page_of_a_server() {
    let mut net = lab();
    let out = run(&mut net, 1, "curl http://192.168.1.2/");
    assert!(out.contains("Hello from the lab server"), "{out}");
    assert!(out.trim_end().ends_with("pc0:~$"), "{out}");
}

#[test]
fn the_scheme_and_the_path_are_optional() {
    let mut net = lab();
    let out = run(&mut net, 1, "curl 192.168.1.2");
    assert!(out.contains("Hello from the lab server"), "{out}");
    let out = run(&mut net, 1, "curl 192.168.1.2/index.html");
    assert!(out.contains("Hello from the lab server"), "{out}");
}

#[test]
fn a_name_is_looked_up_first() {
    let mut net = lab();
    let out = run(&mut net, 1, "curl http://www.lab.local/");
    assert!(out.contains("Hello from the lab server"), "{out}");
}

#[test]
fn an_unknown_path_is_a_404() {
    let mut net = lab();
    let out = run(&mut net, 1, "curl http://192.168.1.2/nothing");
    assert!(out.contains("404 Not Found"), "{out}");
}

#[test]
fn a_server_without_a_page_names_the_site() {
    let mut net = lab();
    web(&mut net, 4, true, "");
    let out = run(&mut net, 1, "curl http://www.lab.local/");
    assert!(out.contains("Welcome to www.lab.local"), "{out}");
}

#[test]
fn the_exchange_is_a_handshake_a_request_an_answer_and_a_close() {
    let mut net = lab();
    // Warm up ARP so the exchange is only TCP.
    run(&mut net, 1, "ping -c 1 192.168.1.2");
    let list: Vec<String> = summaries(&mut net, 1, 1, "curl http://192.168.1.2/")
        .into_iter()
        .filter(|s| s.starts_with("TCP") || s.starts_with("HTTP"))
        .collect();
    let port = list[1].rsplit(' ').next().unwrap().to_string();
    let expected = [
        "TCP SYN to port 80".to_string(),
        format!("TCP SYN, ACK to port {port}"),
        "TCP ACK to port 80".to_string(),
        "HTTP GET /".to_string(),
        "HTTP 200 OK".to_string(),
        "TCP ACK to port 80".to_string(),
        "TCP FIN, ACK to port 80".to_string(),
        format!("TCP FIN, ACK to port {port}"),
        "TCP ACK to port 80".to_string(),
    ];
    assert_eq!(list, expected, "{list:?}");
}

#[test]
fn a_server_with_http_off_refuses() {
    let mut net = lab();
    web(&mut net, 4, false, "");
    let out = run(&mut net, 1, "curl http://192.168.1.2/");
    assert!(out.contains("curl: (7)"), "{out}");
    assert!(out.contains("Connection refused"), "{out}");
    assert!(out.trim_end().ends_with("pc0:~$"), "{out}");
}

#[test]
fn nobody_at_the_address_times_out() {
    let mut net = lab();
    let out = run(&mut net, 1, "curl http://192.168.1.99/");
    assert!(out.contains("curl: (28)"), "{out}");
    assert!(out.trim_end().ends_with("pc0:~$"), "{out}");
}

#[test]
fn an_unknown_name_cannot_be_resolved() {
    let mut net = lab();
    let out = run(&mut net, 1, "curl http://nothing.lab.local/");
    assert!(
        out.contains("curl: (6) Could not resolve host: nothing.lab.local"),
        "{out}"
    );
}

#[test]
fn https_is_explained() {
    let mut net = lab();
    let out = run(&mut net, 1, "curl https://192.168.1.2/");
    assert!(out.contains("curl: (1)"), "{out}");
}

#[test]
fn the_browser_gets_an_event_with_the_page() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "http_get", "device": 1, "url": "http://www.lab.local/"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let http: Vec<&Value> = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["type"] == "http")
        .collect();
    assert_eq!(http.len(), 1, "{events}");
    assert_eq!(http[0]["status"], json!(200));
    assert_eq!(http[0]["body"], json!("Hello from the lab server"));
    assert_eq!(http[0]["device"], json!(1));
    assert!(
        update
            .terminal
            .iter()
            .all(|t| t.device != 1 || !t.text.contains("Hello"))
    );
}

#[test]
fn the_browser_reports_an_error_in_the_event() {
    let mut net = lab();
    web(&mut net, 4, false, "");
    cmd(
        &mut net,
        json!({"cmd": "http_get", "device": 1, "url": "192.168.1.2"}),
    );
    let update = net.run_until_idle();
    let events = serde_json::to_value(&update.events).unwrap();
    let http = events
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "http")
        .unwrap();
    assert_eq!(http["status"], Value::Null);
    assert!(
        http["error"]
            .as_str()
            .unwrap()
            .contains("Connection refused"),
        "{http}"
    );
}

#[test]
fn a_router_passes_the_connection_between_networks() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "router", "Router0");
    add(&mut net, 3, "server", "Server0");
    wire(&mut net, 1, (1, "eth0"), (2, "g0/0"));
    wire(&mut net, 2, (3, "eth0"), (2, "g0/1"));
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/0", "ip": "10.0.1.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_interface", "device": 2, "port": "g0/1", "ip": "10.0.2.1", "mask": "255.255.255.0", "admin_up": true}),
    );
    set_ip(&mut net, 1, "10.0.1.10", "10.0.1.1", "");
    set_ip(&mut net, 3, "10.0.2.10", "10.0.2.1", "");
    web(&mut net, 3, true, "across the router");
    let out = run(&mut net, 1, "curl http://10.0.2.10/");
    assert!(out.contains("across the router"), "{out}");
}

#[test]
fn a_page_loads_through_nat_from_a_public_site() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "wireless_router", "Home");
    add(&mut net, 4, "cloud", "Internet0");
    cmd(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "192.168.0.1", "mask": "255.255.255.0",
        "pool_enabled": true, "pool_first": "192.168.0.100", "pool_size": 20}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_cloud", "device": 4, "range": "203.0.113.0/24", "dhcp": true,
        "sites": [{"name": "example.org", "ip": "198.51.100.10"}]}),
    );
    wire(&mut net, 1, (1, "eth0"), (2, "lan1"));
    wire(&mut net, 2, (2, "internet"), (4, "port1"));
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 1, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
    net.run_until_idle();
    let out = run(&mut net, 1, "curl http://example.org/");
    assert!(out.contains("Welcome to example.org"), "{out}");
    let nat = cmd(&mut net, json!({"cmd": "snapshot", "device": 2}))["snapshot"]["nat"].clone();
    assert!(
        nat.as_array()
            .unwrap()
            .iter()
            .any(|e| e["protocol"] == json!("TCP")),
        "{nat}"
    );
}

#[test]
fn nothing_from_the_internet_opens_a_connection_to_the_home_network() {
    let mut net = Network::new();
    add(&mut net, 1, "pc", "PC0");
    add(&mut net, 2, "wireless_router", "Home");
    add(&mut net, 4, "cloud", "Internet0");
    add(&mut net, 5, "server", "Outside");
    cmd(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "192.168.0.1", "mask": "255.255.255.0",
        "pool_enabled": true, "pool_first": "192.168.0.100", "pool_size": 20}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_cloud", "device": 4, "range": "203.0.113.0/24", "dhcp": true, "sites": []}),
    );
    wire(&mut net, 1, (1, "eth0"), (2, "lan1"));
    wire(&mut net, 2, (2, "internet"), (4, "port1"));
    wire(&mut net, 3, (5, "eth0"), (4, "port2"));
    set_ip(&mut net, 5, "203.0.113.10", "203.0.113.1", "");
    cmd(
        &mut net,
        json!({"cmd": "set_ip", "device": 1, "ip": "", "mask": "", "gateway": "", "dns": "", "dhcp": true}),
    );
    net.run_until_idle();
    let out = run(&mut net, 5, "curl http://203.0.113.100/");
    assert!(out.contains("curl: (28)"), "{out}");
}

#[test]
fn a_laptop_and_a_pc_without_a_server_refuse_connections() {
    let mut net = lab();
    add(&mut net, 5, "laptop", "Laptop0");
    wire(&mut net, 7, (5, "eth0"), (3, "fa0/3"));
    set_ip(&mut net, 5, "192.168.1.20", "", "");
    let out = run(&mut net, 1, "curl http://192.168.1.20/");
    assert!(out.contains("Connection refused"), "{out}");
}

#[test]
fn a_request_can_be_stopped_with_ctrl_c() {
    let mut net = lab();
    cmd(
        &mut net,
        json!({"cmd": "terminal", "device": 1, "line": "curl http://192.168.1.99/"}),
    );
    cmd(&mut net, json!({"cmd": "interrupt", "device": 1}));
    let out: String = net
        .run_until_idle()
        .terminal
        .iter()
        .map(|t| t.text.clone())
        .collect();
    assert!(out.contains("^C"), "{out}");
    assert!(!out.contains("curl: (28)"), "{out}");
}

#[test]
fn a_probe_runs_lines_on_a_copy_and_leaves_the_network_alone() {
    let mut net = lab();
    let reply = cmd(
        &mut net,
        json!({"cmd": "probe", "device": 1, "lines": ["ping -c 1 192.168.1.2", "curl http://192.168.1.2/"]}),
    );
    let out = reply["output"].as_str().unwrap();
    assert!(out.contains("1 received"), "{out}");
    assert!(out.contains("Hello from the lab server"), "{out}");
    // The real PC has learned nothing: its ARP cache is still empty.
    let arp = cmd(&mut net, json!({"cmd": "snapshot", "device": 1}))["snapshot"]["arp"].clone();
    assert_eq!(arp, json!([]));
    assert!(net.run_until_idle().terminal.is_empty());
}

/// A home router (2) with a web server (6) inside at 192.168.0.50, and a server outside (5) on the cloud (4).
fn home_with_a_server() -> Network {
    let mut net = Network::new();
    add(&mut net, 2, "wireless_router", "Home");
    add(&mut net, 4, "cloud", "Internet0");
    add(&mut net, 5, "server", "Outside");
    add(&mut net, 6, "server", "Inside");
    cmd(
        &mut net,
        json!({"cmd": "set_home_router", "device": 2, "address": "192.168.0.1", "mask": "255.255.255.0",
        "pool_enabled": true, "pool_first": "192.168.0.100", "pool_size": 20}),
    );
    cmd(
        &mut net,
        json!({"cmd": "set_cloud", "device": 4, "range": "203.0.113.0/24", "dhcp": true, "sites": []}),
    );
    wire(&mut net, 1, (2, "internet"), (4, "port1"));
    wire(&mut net, 2, (5, "eth0"), (4, "port2"));
    wire(&mut net, 3, (6, "eth0"), (2, "lan1"));
    set_ip(&mut net, 5, "203.0.113.10", "203.0.113.1", "");
    set_ip(&mut net, 6, "192.168.0.50", "192.168.0.1", "");
    web(&mut net, 6, true, "the inside page");
    net.run_until_idle();
    net
}

#[test]
fn a_port_forward_lets_the_internet_reach_a_server_inside() {
    let mut net = home_with_a_server();
    let wan = cmd(&mut net, json!({"cmd": "snapshot", "device": 2}))["snapshot"]["wan_ip"]
        .as_str()
        .unwrap()
        .to_string();
    let url = format!("curl http://{wan}:8080/");
    // Nothing is forwarded yet, so the router drops the SYN.
    assert!(run(&mut net, 5, &url).contains("curl: (28)"));
    cmd(
        &mut net,
        json!({"cmd": "set_port_forwards", "device": 2, "forwards": [{"port": 8080, "ip": "192.168.0.50", "inside_port": 80}]}),
    );
    let out = run(&mut net, 5, &url);
    assert!(out.contains("the inside page"), "{out}");
    let forwards =
        cmd(&mut net, json!({"cmd": "snapshot", "device": 2}))["snapshot"]["forwards"].clone();
    assert_eq!(forwards[0]["port"], json!(8080));
}

#[test]
fn a_forward_to_a_port_with_no_service_is_refused() {
    let mut net = home_with_a_server();
    let wan = cmd(&mut net, json!({"cmd": "snapshot", "device": 2}))["snapshot"]["wan_ip"]
        .as_str()
        .unwrap()
        .to_string();
    cmd(
        &mut net,
        json!({"cmd": "set_port_forwards", "device": 2, "forwards": [{"port": 2525, "ip": "192.168.0.50", "inside_port": 25}]}),
    );
    let out = run(&mut net, 5, &format!("curl http://{wan}:2525/"));
    assert!(out.contains("Connection refused"), "{out}");
}

#[test]
fn port_forwards_are_checked() {
    let mut net = home_with_a_server();
    let twice = send_raw(
        &mut net,
        json!({"cmd": "set_port_forwards", "device": 2, "forwards": [
        {"port": 80, "ip": "192.168.0.50", "inside_port": 80}, {"port": 80, "ip": "192.168.0.51", "inside_port": 80}]}),
    );
    assert_eq!(twice["ok"], json!(false), "{twice}");
    let bad = send_raw(
        &mut net,
        json!({"cmd": "set_port_forwards", "device": 2, "forwards": [{"port": 80, "ip": "nope", "inside_port": 80}]}),
    );
    assert_eq!(bad["ok"], json!(false), "{bad}");
}

fn send_raw(net: &mut Network, value: Value) -> Value {
    send(net, value)
}
