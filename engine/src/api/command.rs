//! The commands the app sends, as they arrive in JSON.

use super::*;

#[derive(Deserialize)]
pub struct DnsRecordIn {
    pub name: String,
    pub ip: String,
}

fn default_priority() -> u16 {
    crate::switch::stp::DEFAULT_PRIORITY
}

fn one() -> u16 {
    1
}

#[derive(Deserialize)]
pub struct ForwardIn {
    pub port: u16,
    pub ip: String,
    pub inside_port: u16,
}

#[derive(Deserialize)]
pub struct AclIn {
    pub name: String,
    pub kind: String,
    pub rules: Vec<String>,
}

#[derive(Deserialize)]
pub struct AclBindingIn {
    pub port: String,
    #[serde(default)]
    pub inbound: String,
    #[serde(default)]
    pub outbound: String,
}

#[derive(Deserialize)]
pub struct VlanIn {
    pub id: u16,
    pub name: String,
}

#[derive(Deserialize)]
pub struct OspfNetworkIn {
    pub network: String,
    pub wildcard: String,
}

#[derive(Deserialize)]
pub struct Endpoint {
    pub device: DeviceId,
    pub port: String,
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Reset,
    AddDevice {
        id: DeviceId,
        kind: Kind,
        name: String,
        /// Port count, for devices that come in more than one size, such as hubs.
        #[serde(default)]
        ports: Option<usize>,
        /// The radio of a laptop.
        #[serde(default)]
        wifi: Wifi,
        /// Serial ports of a router, named s0/0 and up.
        #[serde(default)]
        serial: Option<usize>,
    },
    /// Where a device is on the canvas. Wi-Fi range depends on it.
    SetPosition {
        device: DeviceId,
        x: f64,
        y: f64,
    },
    /// The network a laptop tries to join. An empty name joins nothing.
    SetWifi {
        device: DeviceId,
        ssid: String,
        passphrase: String,
    },
    /// The network an access point offers.
    SetAccessPoint {
        device: DeviceId,
        ssid: String,
        channel: u8,
        security: Security,
        passphrase: String,
    },
    RemoveDevice {
        id: DeviceId,
    },
    Rename {
        id: DeviceId,
        name: String,
    },
    Connect {
        link: LinkId,
        a: Endpoint,
        b: Endpoint,
        cable: Cable,
    },
    Disconnect {
        link: LinkId,
    },
    /// Empty strings clear a field. A missing mask gets the classful default.
    SetIp {
        device: DeviceId,
        ip: String,
        mask: String,
        gateway: String,
        dns: String,
        /// Take the address from a DHCP server. The fields above are not used then.
        #[serde(default)]
        dhcp: bool,
    },
    /// What a server hands out and answers. Only servers have services.
    SetServices {
        device: DeviceId,
        dhcp_enabled: bool,
        dhcp_first: String,
        dhcp_size: u16,
        #[serde(default)]
        dns_enabled: bool,
        /// Each record is a name and an address.
        #[serde(default)]
        dns_records: Vec<DnsRecordIn>,
        #[serde(default)]
        http_enabled: bool,
        /// The text of the page. Empty means a short page that names the site.
        #[serde(default)]
        http_page: String,
        #[serde(default)]
        email_enabled: bool,
        /// The part of an address after the @.
        #[serde(default)]
        email_domain: String,
        /// User names, each with a mailbox.
        #[serde(default)]
        email_users: Vec<String>,
    },
    /// Sends a message by SMTP from the Mail tab of a device. The result comes back as a `mail` event.
    MailSend {
        device: DeviceId,
        server: String,
        from: String,
        to: String,
        subject: String,
        body: String,
    },
    /// Fetches a mailbox by POP3 from the Mail tab of a device. The result comes back as a `mail` event.
    MailFetch {
        device: DeviceId,
        server: String,
        user: String,
    },
    /// A web request from the Browser tab of a device. The answer comes back as an `http` event.
    HttpGet {
        device: DeviceId,
        url: String,
    },
    /// Shuts a switch port down, or switches it on.
    SetPort {
        device: DeviceId,
        port: String,
        up: bool,
    },
    /// Turns spanning tree on or off for a switch. The priority is a multiple of 4096.
    SetStp {
        device: DeviceId,
        enabled: bool,
        #[serde(default = "default_priority")]
        priority: u16,
    },
    /// Replaces the port forwards of a home router or a wireless router.
    SetPortForwards {
        device: DeviceId,
        forwards: Vec<ForwardIn>,
    },
    /// Replaces the access lists of a router and where each is applied. A rule is a line such as
    /// `deny tcp host 192.168.1.10 any eq www`. A list is `standard` or `extended`.
    SetAcls {
        device: DeviceId,
        acls: Vec<AclIn>,
        bindings: Vec<AclBindingIn>,
    },
    /// What a cable does to the frames on it: the share it loses, from 0 to 100, and the time it adds.
    SetLink {
        link: LinkId,
        #[serde(default)]
        loss: u8,
        #[serde(default)]
        delay_ms: u32,
    },
    /// Says whether a cable is longer than its medium reaches. A cable that is too long has no link.
    SetCableLength {
        link: LinkId,
        too_long: bool,
    },
    /// Loses `count` frames on a cable, after `skip` frames have gone through.
    DropFrames {
        link: LinkId,
        #[serde(default)]
        skip: u32,
        count: u32,
    },
    /// Replaces the VLANs of a switch. VLAN 1 is always there.
    SetVlans {
        device: DeviceId,
        vlans: Vec<VlanIn>,
    },
    /// Sets one port of a switch to carry one VLAN (`access`) or several (`trunk`).
    SetSwitchport {
        device: DeviceId,
        port: String,
        mode: String,
        #[serde(default = "one")]
        vlan: u16,
        #[serde(default)]
        allowed: Vec<u16>,
    },
    /// The home side of a wireless router. An empty address clears it.
    SetHomeRouter {
        device: DeviceId,
        address: String,
        mask: String,
        pool_enabled: bool,
        pool_first: String,
        pool_size: u16,
    },
    /// The public network of an Internet cloud, as an address with a prefix such as 203.0.113.0/24.
    SetCloud {
        device: DeviceId,
        range: String,
        dhcp: bool,
        sites: Vec<DnsRecordIn>,
    },
    /// Makes a router a home router: DHCP on both sides and NAT.
    MakeHome {
        device: DeviceId,
        lan: String,
        wan: String,
    },
    /// The DHCP pool on the home side of a home router.
    SetHomePool {
        device: DeviceId,
        enabled: bool,
        first: String,
        size: u16,
    },
    /// Sets the address of one router interface. An empty address clears it.
    SetInterface {
        device: DeviceId,
        port: String,
        ip: String,
        mask: String,
        admin_up: bool,
    },
    /// Creates or changes a sub-interface of a router, such as g0/0.10 for VLAN 10.
    SetSubinterface {
        device: DeviceId,
        port: String,
        vlan: u16,
        ip: String,
        mask: String,
        admin_up: bool,
    },
    RemoveSubinterface {
        device: DeviceId,
        port: String,
    },
    /// Turns RIP on or off. The networks are classful, such as 192.168.1.0 or 10.0.0.0.
    SetRip {
        device: DeviceId,
        enabled: bool,
        networks: Vec<String>,
    },
    /// Turns OSPF on or off. Every network is in area 0. The wildcard is a mask with its bits turned over, such as 0.0.0.255.
    SetOspf {
        device: DeviceId,
        enabled: bool,
        process: u16,
        networks: Vec<OspfNetworkIn>,
    },
    AddStaticRoute {
        device: DeviceId,
        network: String,
        mask: String,
        next_hop: String,
    },
    RemoveStaticRoute {
        device: DeviceId,
        index: usize,
    },
    Terminal {
        device: DeviceId,
        line: String,
    },
    Interrupt {
        device: DeviceId,
    },
    /// Settings of a router or a switch kept as configuration lines, typed back in silently.
    SetConfigLines {
        device: DeviceId,
        lines: Vec<String>,
    },
    /// The words that can finish the word at the end of `line`, for Tab.
    Complete {
        device: DeviceId,
        line: String,
    },
    Prompt {
        device: DeviceId,
    },
    SendPdu {
        src: DeviceId,
        dst: DeviceId,
    },
    /// Types lines at a terminal on a copy of the network and returns what the terminal printed.
    /// The network itself is not touched, so a check can try a ping without leaving a trace.
    Probe {
        device: DeviceId,
        lines: Vec<String>,
    },
    ClearPdus,
    ClearArp {
        device: DeviceId,
    },
    ClearMacTable {
        device: DeviceId,
    },
    ClearTraffic {
        device: DeviceId,
    },
    Snapshot {
        device: DeviceId,
    },
    /// Runs to the next frame being made or received, and stops.
    Step,
    /// Goes back one event.
    Back,
    /// Turns the history that Back needs on or off.
    Record {
        on: bool,
    },
    EventLog,
    EventDetail {
        index: usize,
    },
}
