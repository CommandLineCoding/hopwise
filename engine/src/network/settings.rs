//! Settings that the page changes, and the tables it clears.

use super::*;

impl Network {
    // Settings and tables

    pub fn set_pc_config(
        &mut self,
        id: DeviceId,
        cfg: crate::pc::IpConfig,
        dhcp: bool,
    ) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Pc(_)) => {}
            Some(_) => return Err("this device has no address settings".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                pc.set_addressing(ctx, cfg, dhcp);
            }
        })
        .map(|_| ())
    }

    /// Sets what a server hands out and answers. DHCP can only be on when the pool fits the server's network.
    pub fn set_services(&mut self, id: DeviceId, s: ServiceSettings) -> Result<(), String> {
        let Some(Device::Pc(pc)) = self.devices.get_mut(&id) else {
            return Err("only a server has services".to_string());
        };
        if pc.kind() != Kind::Server {
            return Err("only a server has services".to_string());
        }
        if s.dhcp_enabled {
            let first = s.dhcp_first.ok_or("Enter the first address of the pool")?;
            let cfg = pc.config();
            crate::services::DhcpService::check(first, s.dhcp_size, cfg.ip.zip(cfg.mask))?;
        }
        let dhcp = &mut pc.services.dhcp;
        dhcp.enabled = s.dhcp_enabled;
        dhcp.first = s.dhcp_first;
        dhcp.size = s.dhcp_size;
        dhcp.trim_leases();
        pc.services.dns.enabled = s.dns_enabled;
        pc.services.dns.records = s.dns_records;
        if s.http_page.len() > 2000 {
            return Err("The page can have up to 2000 characters".to_string());
        }
        pc.services.http.enabled = s.http_enabled;
        pc.services.http.page = s.http_page;
        if s.email_users.len() > 32 {
            return Err("A mail server can have up to 32 users".to_string());
        }
        if s.email_enabled && s.email_domain.is_empty() {
            return Err("Enter the mail domain, such as lab.local".to_string());
        }
        let email = &mut pc.services.email;
        email.enabled = s.email_enabled;
        email.domain = s.email_domain;
        email.users = s.email_users;
        email.trim();
        Ok(())
    }

    /// Sends a message for a device, as the Mail tab does.
    pub fn mail_send(
        &mut self,
        id: DeviceId,
        server: &str,
        from: &str,
        to: &str,
        subject: &str,
        body: &str,
    ) -> Result<(), String> {
        if !matches!(self.devices.get(&id), Some(Device::Pc(_))) {
            return Err("this device has no mail client".to_string());
        }
        let mut problem = Ok(());
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                problem = pc.mail_send(ctx, server, from, to, subject, body);
            }
        })?;
        problem
    }

    /// Fetches a mailbox for a device, as the Mail tab does.
    pub fn mail_fetch(&mut self, id: DeviceId, server: &str, user: &str) -> Result<(), String> {
        if !matches!(self.devices.get(&id), Some(Device::Pc(_))) {
            return Err("this device has no mail client".to_string());
        }
        let mut problem = Ok(());
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                problem = pc.mail_fetch(ctx, server, user);
            }
        })?;
        problem
    }

    /// Starts a web request for a device, as the Browser tab does.
    pub fn http_get(&mut self, id: DeviceId, url: &str) -> Result<(), String> {
        if !matches!(self.devices.get(&id), Some(Device::Pc(_))) {
            return Err("this device has no browser".to_string());
        }
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                pc.http_get(ctx, url, true);
            }
        })
        .map(|_| ())
    }

    pub fn clear_arp(&mut self, id: DeviceId) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Pc(pc)) => {
                pc.clear_arp();
                Ok(())
            }
            Some(Device::Router(r)) => {
                r.clear_arp();
                Ok(())
            }
            _ => Err("this device has no ARP cache".to_string()),
        }
    }

    /// Sets the address of one router interface and switches it on or off.
    /// Shuts a switch port down or switches it on again. A port that is shut down has no link.
    pub fn set_port_forwards(
        &mut self,
        id: DeviceId,
        list: Vec<crate::router::Forward>,
    ) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::WirelessRouter(w)) => w.set_forwards(list),
            Some(Device::Router(r)) => r.set_forwards(list),
            _ => Err("only a home router has port forwarding".to_string()),
        }
    }

    /// Replaces the access lists of a router. Bindings name a port, an inbound list and an outbound list.
    pub fn set_acls(
        &mut self,
        id: DeviceId,
        lists: Vec<(String, bool, Vec<String>)>,
        bindings: Vec<(String, String, String)>,
    ) -> Result<(), String> {
        let mut resolved = Vec::new();
        for (port, inbound, outbound) in bindings {
            let index = {
                let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
                d.port_index(&port)
                    .or_else(|| match self.devices.get(&id) {
                        Some(Device::Router(r)) => r.interface_index(&port),
                        _ => None,
                    })
                    .ok_or(format!("{} has no port {port}", d.name()))?
            };
            resolved.push((index, inbound, outbound));
        }
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.set_acls(lists, resolved),
            _ => Err("only a router has access lists".to_string()),
        }
    }

    /// Turns spanning tree on or off for a switch, and sets its priority.
    pub fn set_stp(&mut self, id: DeviceId, enabled: bool, priority: u16) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Switch(s)) if s.kind() == Kind::Switch => {}
            Some(_) => return Err("only a switch runs spanning tree".to_string()),
            None => return Err(format!("no device {id}")),
        }
        if priority % 4096 != 0 || priority > 61440 {
            return Err("The priority is a multiple of 4096, from 0 to 61440".to_string());
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Switch(s) = d {
                s.set_stp(ctx, enabled, priority);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// Sets how a cable behaves: the share of frames it loses and the time it adds to each frame.
    pub fn set_link(&mut self, link: LinkId, loss: u8, delay_ms: u32) -> Result<(), String> {
        if loss > 100 {
            return Err("Loss is a percentage from 0 to 100".to_string());
        }
        if delay_ms > 2000 {
            return Err("A cable can add up to 2000 ms".to_string());
        }
        let l = self.links.get_mut(&link).ok_or(format!("no link {link}"))?;
        if l.wireless {
            return Err("A Wi-Fi link has no cable settings".to_string());
        }
        l.loss = loss;
        l.delay_us = Time::from(delay_ms) * 1000;
        Ok(())
    }

    /// Says that a cable is longer than its medium reaches. The link goes down until it is shorter.
    pub fn set_cable_too_long(&mut self, link: LinkId, too_long: bool) -> Result<(), String> {
        let l = self.links.get_mut(&link).ok_or(format!("no link {link}"))?;
        if l.wireless {
            return Err("A Wi-Fi link has no cable".to_string());
        }
        if l.too_long == too_long {
            return Ok(());
        }
        l.too_long = too_long;
        let (a, b) = (l.a.0, l.b.0);
        self.refresh_links_of(a);
        self.refresh_links_of(b);
        Ok(())
    }

    /// Loses `count` frames on a cable, after letting `skip` frames through.
    pub fn drop_frames(&mut self, link: LinkId, skip: u32, count: u32) -> Result<(), String> {
        let l = self.links.get_mut(&link).ok_or(format!("no link {link}"))?;
        l.skip = skip;
        l.drop = count.min(100);
        Ok(())
    }

    /// Replaces the VLAN list of a switch.
    pub fn set_vlans(&mut self, id: DeviceId, list: Vec<(u16, String)>) -> Result<(), String> {
        let Some(Device::Switch(s)) = self.devices.get_mut(&id) else {
            return Err("only a switch has VLANs".to_string());
        };
        if s.kind() != Kind::Switch {
            return Err("only a switch has VLANs".to_string());
        }
        for (v, _) in &list {
            if !(1..=4094).contains(v) {
                return Err(format!(
                    "VLAN {v} is out of range. Use a number from 1 to 4094"
                ));
            }
        }
        s.set_vlans(list);
        Ok(())
    }

    /// Sets how one port of a switch treats VLANs.
    pub fn set_switchport(
        &mut self,
        id: DeviceId,
        port: &str,
        mode: crate::switch::PortMode,
    ) -> Result<(), String> {
        let index = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(port)
                .ok_or(format!("{} has no port {port}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Switch(s)) if s.kind() == Kind::Switch => s.set_port_mode(index, mode),
            _ => return Err("only a switch has VLAN ports".to_string()),
        }
        Ok(())
    }

    pub fn set_port_enabled(&mut self, id: DeviceId, port: &str, on: bool) -> Result<(), String> {
        let index = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(port)
                .ok_or(format!("{} has no port {port}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Switch(s)) => s.set_enabled(index, on),
            _ => return Err("only a switch has ports that can be shut down".to_string()),
        }
        self.refresh_links_of(id);
        Ok(())
    }

    pub fn set_interface(
        &mut self,
        id: DeviceId,
        port: &str,
        addr: Option<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
        admin_up: bool,
    ) -> Result<(), String> {
        let index = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(port)
                .ok_or(format!("{} has no port {port}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.set_interface(index, addr, admin_up),
            _ => return Err("only a router has interface settings".to_string()),
        }
        self.refresh_links_of(id);
        // RIP has to learn that the ports it speaks on may have changed.
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.rip_refresh(ctx);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// Creates or changes a sub-interface, such as g0/0.10 tagged with VLAN 10.
    pub fn set_subinterface(
        &mut self,
        id: DeviceId,
        name: &str,
        vlan: u16,
        addr: Option<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
        admin_up: bool,
    ) -> Result<(), String> {
        let (parent_name, number) = name
            .split_once('.')
            .and_then(|(p, n)| n.parse::<u16>().ok().map(|n| (p, n)))
            .ok_or(format!(
                "{name} is not a sub-interface name such as g0/0.10"
            ))?;
        if !(1..=4094).contains(&vlan) {
            return Err(format!(
                "VLAN {vlan} is out of range. Use a number from 1 to 4094"
            ));
        }
        let parent = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(parent_name)
                .ok_or(format!("{} has no port {parent_name}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => {
                r.set_subinterface(parent, number, Some(vlan), addr, admin_up);
            }
            _ => return Err("only a router has sub-interfaces".to_string()),
        }
        self.after_interface_change(id)
    }

    pub fn remove_subinterface(&mut self, id: DeviceId, name: &str) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => {
                if !r.remove_subinterface_named(name) {
                    return Err(format!("There is no sub-interface {name}"));
                }
            }
            _ => return Err("only a router has sub-interfaces".to_string()),
        }
        self.after_interface_change(id)
    }

    pub(super) fn after_interface_change(&mut self, id: DeviceId) -> Result<(), String> {
        self.refresh_links_of(id);
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.rip_refresh(ctx);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// Turns RIP on or off for a router and sets the networks it covers.
    /// Makes a router a home router. `lan` and `wan` are port names such as g0/0.
    pub fn make_home(&mut self, id: DeviceId, lan: &str, wan: &str) -> Result<(), String> {
        let (lan, wan) = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            if !matches!(d, Device::Router(_)) {
                return Err("only a router can be a home router".to_string());
            }
            let find = |name: &str| {
                d.port_index(name)
                    .ok_or(format!("{} has no port {name}", d.name()))
            };
            (find(lan)?, find(wan)?)
        };
        if lan == wan {
            return Err("the home side and the internet side are different ports".to_string());
        }
        if let Some(Device::Router(r)) = self.devices.get_mut(&id) {
            r.make_home(id, lan, wan);
        }
        Ok(())
    }

    /// The DHCP pool on the home side of a home router.
    pub fn set_home_pool(
        &mut self,
        id: DeviceId,
        enabled: bool,
        first: Option<std::net::Ipv4Addr>,
        size: u16,
    ) -> Result<(), String> {
        let Some(Device::Router(r)) = self.devices.get_mut(&id) else {
            return Err("only a home router has a pool".to_string());
        };
        if r.wan_port().is_none() {
            return Err("only a home router has a pool".to_string());
        }
        r.set_home_pool(enabled, first, size);
        Ok(())
    }

    /// The public network of an Internet cloud, whether it hands out addresses, and its sites.
    pub fn set_cloud(
        &mut self,
        id: DeviceId,
        range: (std::net::Ipv4Addr, std::net::Ipv4Addr),
        dhcp: bool,
        sites: Vec<(String, std::net::Ipv4Addr)>,
    ) -> Result<(), String> {
        let Some(Device::Cloud(c)) = self.devices.get_mut(&id) else {
            return Err("only an Internet cloud has public sites".to_string());
        };
        crate::cloud::Cloud::check(range.0, range.1, &sites)?;
        c.set(range.0, range.1, dhcp, sites);
        Ok(())
    }

    /// The home side of a wireless router: its address and the pool DHCP hands out from.
    pub fn set_home_router(
        &mut self,
        id: DeviceId,
        lan: Option<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
        pool: (bool, Option<std::net::Ipv4Addr>, u16),
    ) -> Result<(), String> {
        let Some(Device::WirelessRouter(w)) = self.devices.get_mut(&id) else {
            return Err("only a wireless router has a home network to set".to_string());
        };
        w.set_lan(lan);
        w.router_mut().set_home_pool(pool.0, pool.1, pool.2);
        Ok(())
    }

    pub fn set_ospf(
        &mut self,
        id: DeviceId,
        enabled: bool,
        process: u16,
        networks: Vec<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
    ) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Router(_)) => {}
            Some(_) => return Err("only a router runs OSPF".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.set_ospf(ctx, enabled, process, networks);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    pub fn set_rip(
        &mut self,
        id: DeviceId,
        enabled: bool,
        networks: Vec<std::net::Ipv4Addr>,
    ) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Router(_)) => {}
            Some(_) => return Err("only a router runs RIP".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.set_rip(ctx, enabled, networks);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    pub fn add_static_route(
        &mut self,
        id: DeviceId,
        network: std::net::Ipv4Addr,
        mask: std::net::Ipv4Addr,
        next_hop: std::net::Ipv4Addr,
    ) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.add_static(network, mask, next_hop),
            Some(_) => Err("only a router has static routes".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    pub fn remove_static_route(&mut self, id: DeviceId, index: usize) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.remove_static(index),
            Some(_) => Err("only a router has static routes".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    pub fn clear_mac_table(&mut self, id: DeviceId) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Switch(s)) => {
                s.clear_mac_table();
                Ok(())
            }
            Some(Device::WirelessRouter(w)) => {
                w.clear_mac_table();
                Ok(())
            }
            _ => Err("this device has no MAC table".to_string()),
        }
    }

    pub fn clear_traffic(&mut self, id: DeviceId) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Pc(pc)) => pc.clear_traffic(),
            Some(Device::Switch(s)) => s.clear_traffic(),
            Some(Device::Hub(h)) => h.clear_traffic(),
            Some(Device::Router(r)) => r.clear_traffic(),
            Some(Device::WirelessRouter(w)) => w.clear_traffic(),
            Some(Device::Cloud(c)) => c.clear_traffic(),
            None => return Err(format!("no device {id}")),
        }
        Ok(())
    }
}
