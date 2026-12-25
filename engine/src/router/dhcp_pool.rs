//! A DHCP server on a router, set up as on IOS: `ip dhcp pool`, `network`, `default-router`,
//! `dns-server` and `ip dhcp excluded-address`.
//!
//! The router answers a client on any interface whose network a pool covers. The pool hands
//! out every host address of its network except the excluded ones and the router's own.
//! `ip helper-address`, which passes the request on to a server on another network, is not here:
//! the DHCP messages in Hopwise do not carry the relay address a server needs to pick a pool.

use std::net::Ipv4Addr;

use super::*;
use crate::dhcp;
use crate::frame::{Dhcp, DhcpKind};
use crate::services::DhcpService;

/// The most addresses one excluded range can name, so a typing slip cannot cost much.
const MAX_EXCLUDED: u32 = 4096;

#[derive(Clone, Default)]
pub(super) struct Pool {
    pub(super) name: String,
    network: Option<(Ipv4Addr, Ipv4Addr)>,
    default_router: Option<Ipv4Addr>,
    dns: Option<Ipv4Addr>,
    service: DhcpService,
}

#[derive(Clone, Default)]
pub(super) struct DhcpPools {
    pools: Vec<Pool>,
    excluded: Vec<(Ipv4Addr, Ipv4Addr)>,
    /// Pools taken away while kept lines are typed back in. A pool made again with the same name
    /// gets its leases back, so a client keeps its address.
    earlier: Vec<Pool>,
}

impl Router {
    /// `ip dhcp pool NAME`: the index of the pool, made if it is new.
    pub(super) fn dhcp_pool(&mut self, name: &str) -> usize {
        if let Some(i) = self.dhcp.pools.iter().position(|p| p.name == name) {
            return i;
        }
        let pool = match self.dhcp.earlier.iter().position(|p| p.name == name) {
            Some(i) => {
                let old = self.dhcp.earlier.remove(i);
                Pool {
                    name: old.name,
                    service: old.service,
                    ..Pool::default()
                }
            }
            None => Pool {
                name: name.to_string(),
                ..Pool::default()
            },
        };
        self.dhcp.pools.push(pool);
        self.dhcp.pools.len() - 1
    }

    pub(super) fn dhcp_remove_pool(&mut self, name: &str) -> bool {
        let before = self.dhcp.pools.len();
        self.dhcp.pools.retain(|p| p.name != name);
        self.dhcp.pools.len() != before
    }

    /// `network` inside a pool.
    pub(super) fn dhcp_set_network(
        &mut self,
        index: usize,
        ip: Ipv4Addr,
        mask: Ipv4Addr,
    ) -> Result<(), String> {
        let Some(prefix) = prefix_len(mask) else {
            return Err("The subnet mask must be a run of 1 bits followed by 0 bits".to_string());
        };
        if prefix > 30 {
            return Err("A pool needs a network with room for hosts, /30 or larger".to_string());
        }
        let network = network_address(ip, mask);
        let hosts = (!u32::from(mask)).saturating_sub(1);
        let Some(pool) = self.dhcp.pools.get_mut(index) else {
            return Err("The pool is gone. Type ip dhcp pool again".to_string());
        };
        pool.network = Some((network, mask));
        pool.service.enabled = true;
        pool.service.first = Some(Ipv4Addr::from(u32::from(network) + 1));
        pool.service.size = hosts.min(u32::from(u16::MAX)) as u16;
        pool.service.trim_leases();
        Ok(())
    }

    pub(super) fn dhcp_set_router(&mut self, index: usize, ip: Option<Ipv4Addr>) {
        if let Some(pool) = self.dhcp.pools.get_mut(index) {
            pool.default_router = ip;
        }
    }

    pub(super) fn dhcp_set_dns(&mut self, index: usize, ip: Option<Ipv4Addr>) {
        if let Some(pool) = self.dhcp.pools.get_mut(index) {
            pool.dns = ip;
        }
    }

    /// `ip dhcp excluded-address FIRST [LAST]`. With `add` false, the range is taken off the list.
    pub(super) fn dhcp_exclude(
        &mut self,
        first: Ipv4Addr,
        last: Ipv4Addr,
        add: bool,
    ) -> Result<(), String> {
        if u32::from(last) < u32::from(first) {
            return Err("The last address comes before the first".to_string());
        }
        if u32::from(last) - u32::from(first) >= MAX_EXCLUDED {
            return Err(format!(
                "A range can name up to {MAX_EXCLUDED} addresses in Hopwise"
            ));
        }
        self.dhcp.excluded.retain(|r| *r != (first, last));
        if add {
            self.dhcp.excluded.push((first, last));
        }
        Ok(())
    }

    fn dhcp_excluded(&self, ip: Ipv4Addr) -> bool {
        let a = u32::from(ip);
        self.dhcp
            .excluded
            .iter()
            .any(|(f, l)| a >= u32::from(*f) && a <= u32::from(*l))
    }

    /// True when the router has a pool, so a DHCP message on a plain router is for it.
    pub(super) fn dhcp_serving(&self) -> bool {
        !self.dhcp.pools.is_empty()
    }

    /// A discover or a request came in on `port`.
    pub(super) fn dhcp_on_message(&mut self, ctx: &mut Ctx, port: usize, d: Dhcp) {
        if !matches!(d.kind, DhcpKind::Discover | DhcpKind::Request) {
            ctx.note("DHCP: a router with a pool answers discovers and requests, so this message is ignored.");
            return;
        }
        let Some((ip, _)) = self.ifaces[port].addr else {
            ctx.note(format!(
                "DHCP: {} has no address, so the router cannot serve one there.",
                self.port_name(port)
            ));
            return;
        };
        let Some(index) = self
            .dhcp
            .pools
            .iter()
            .position(|p| p.network.is_some_and(|(n, m)| same_subnet(n, ip, m)))
        else {
            ctx.note(format!(
                "DHCP: no pool covers the network of {}, so the message is ignored.",
                self.port_name(port)
            ));
            return;
        };
        // The pool skips the excluded addresses and every address of the router.
        let mut taken: Vec<Ipv4Addr> = self
            .ifaces
            .iter()
            .filter_map(|i| i.addr.map(|a| a.0))
            .collect();
        let pool = &self.dhcp.pools[index];
        let (network, mask) = pool.network.expect("network");
        if let Some(first) = pool.service.first {
            for i in 0..u32::from(pool.service.size) {
                let candidate = Ipv4Addr::from(u32::from(first) + i);
                if self.dhcp_excluded(candidate) {
                    taken.push(candidate);
                }
            }
        }
        let offer = dhcp::Offer {
            ip,
            mask,
            gateway: pool.default_router,
            dns: pool.dns,
        };
        let name = pool.name.clone();
        ctx.note(format!(
            "DHCP: pool {name} covers {network}/{}, the network of {}, so the router answers.",
            prefix_len(mask).unwrap_or(0),
            self.port_name(port)
        ));
        let served = dhcp::serve(&mut self.dhcp.pools[index].service, &offer, &taken, &d);
        match served {
            dhcp::Served::Ignore(note) => ctx.note(note),
            dhcp::Served::Reply { message, note } => {
                ctx.note(note);
                let client = message.client;
                let packet = Ipv4Packet {
                    src: ip,
                    dst: Ipv4Addr::BROADCAST,
                    ttl: ROUTER_TTL,
                    body: IpBody::Dhcp(message),
                };
                self.transmit(ctx, port, client, packet);
            }
        }
    }

    /// `show ip dhcp binding`.
    pub(super) fn show_dhcp_bindings(&self) -> String {
        let mut out =
            String::from("IP address       Client-ID/Hardware address  Lease expiration  Type\r\n");
        for p in &self.dhcp.pools {
            for row in p.service.leases() {
                out.push_str(&format!(
                    "{:<16} {:<27} {:<17} Automatic\r\n",
                    row.ip, row.mac, "Infinite"
                ));
            }
        }
        out
    }

    /// The lines of the excluded ranges and the pools, as `show running-config` prints them
    /// with `!` between, or as configuration lines with `exit` after each pool.
    pub(super) fn dhcp_lines(&self, kept: bool) -> Vec<String> {
        let mut out = Vec::new();
        for (f, l) in &self.dhcp.excluded {
            if f == l {
                out.push(format!("ip dhcp excluded-address {f}"));
            } else {
                out.push(format!("ip dhcp excluded-address {f} {l}"));
            }
        }
        if !kept && !self.dhcp.excluded.is_empty() {
            out.push("!".to_string());
        }
        for p in &self.dhcp.pools {
            out.push(format!("ip dhcp pool {}", p.name));
            if let Some((n, m)) = p.network {
                out.push(format!(" network {n} {m}"));
            }
            if let Some(r) = p.default_router {
                out.push(format!(" default-router {r}"));
            }
            if let Some(d) = p.dns {
                out.push(format!(" dns-server {d}"));
            }
            out.push(if kept { "exit" } else { "!" }.to_string());
        }
        out
    }

    /// Before kept lines are typed back in: no pools, and the leases wait for their pool.
    pub(super) fn dhcp_clear(&mut self) {
        let pools = std::mem::take(&mut self.dhcp.pools);
        self.dhcp.earlier = pools;
        self.dhcp.excluded.clear();
    }

    pub(super) fn dhcp_forget_earlier(&mut self) {
        self.dhcp.earlier.clear();
    }
}
