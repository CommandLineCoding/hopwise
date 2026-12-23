//! Joining and leaving Wi-Fi networks as devices are moved or reconfigured.
//!
//! A joined laptop is a wireless link between one radio slot of an access point and the radio
//! of the laptop. It is kept in `wifi_links` and in the link tables, and it is rebuilt from the
//! settings and the positions whenever either changes, so it is never saved in a lab.

use super::*;
use crate::pc::WifiStatus;
use crate::wifi::{RANGE, STAY_EXTRA, Security, Signal, distance};

/// Wireless links count up from here, so they never collide with the ids of cables.
const WIFI_LINK_BASE: LinkId = 1_000_000;

#[derive(Clone, Copy)]
pub(super) struct Joined {
    ap: DeviceId,
    slot: usize,
    link: LinkId,
    signal: Signal,
}

struct ApView {
    id: DeviceId,
    ssid: String,
    security: Security,
    passphrase: String,
    pos: (f64, f64),
    /// Port numbers of the radio slots.
    slots: Vec<usize>,
}

/// One row of the networks a laptop can see.
#[derive(Serialize)]
pub struct NetworkRow {
    pub ssid: String,
    pub security: &'static str,
    pub signal: Signal,
}

#[derive(Serialize)]
pub struct WifiView {
    pub ssid: String,
    /// `off`, `joined`, `not_found` or `wrong_key`.
    pub status: &'static str,
    pub ap: Option<String>,
    pub signal: Option<Signal>,
    pub networks: Vec<NetworkRow>,
}

#[derive(Serialize)]
pub struct ClientRow {
    pub name: String,
    pub mac: String,
    pub signal: Signal,
    pub address: String,
}

impl Network {
    fn position(&self, id: DeviceId) -> (f64, f64) {
        self.positions.get(&id).copied().unwrap_or((0.0, 0.0))
    }

    pub fn set_position(&mut self, id: DeviceId, x: f64, y: f64) -> Result<(), String> {
        if !self.devices.contains_key(&id) {
            return Err(format!("no device {id}"));
        }
        if !x.is_finite() || !y.is_finite() {
            return Err("a position is two numbers".to_string());
        }
        self.positions.insert(id, (x, y));
        self.wifi_update();
        Ok(())
    }

    /// Sets the network a laptop tries to join. An empty name leaves any network.
    pub fn set_station(
        &mut self,
        id: DeviceId,
        ssid: String,
        passphrase: String,
    ) -> Result<(), String> {
        if ssid.chars().count() > 32 || passphrase.chars().count() > 63 {
            return Err(
                "The network name is up to 32 characters and the passphrase up to 63".to_string(),
            );
        }
        match self.devices.get_mut(&id) {
            Some(Device::Pc(pc)) if pc.has_radio() => {
                pc.wifi.ssid = ssid;
                pc.wifi.passphrase = passphrase;
            }
            Some(_) => return Err("this device has no Wi-Fi radio".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.wifi_update();
        Ok(())
    }

    pub fn set_access_point(
        &mut self,
        id: DeviceId,
        ssid: String,
        channel: u8,
        security: Security,
        passphrase: String,
    ) -> Result<(), String> {
        crate::wifi::ApSettings::check(&ssid, channel, security, &passphrase)?;
        match self.devices.get_mut(&id) {
            Some(device) => match device.radio_mut() {
                Some(ap) => {
                    *ap = crate::wifi::ApSettings {
                        ssid,
                        channel,
                        security,
                        passphrase,
                    };
                }
                None => return Err("only an access point has a network to offer".to_string()),
            },
            None => return Err(format!("no device {id}")),
        }
        self.wifi_update();
        Ok(())
    }

    fn access_points(&self) -> Vec<ApView> {
        self.devices
            .iter()
            .filter_map(|(id, d)| {
                d.radio().map(|(ap, slots)| ApView {
                    id: *id,
                    ssid: ap.ssid.clone(),
                    security: ap.security,
                    passphrase: ap.passphrase.clone(),
                    pos: self.position(*id),
                    slots,
                })
            })
            .collect()
    }

    fn free_slot(&self, ap: &ApView) -> Option<usize> {
        ap.slots
            .iter()
            .copied()
            .find(|slot| !self.ports.contains_key(&(ap.id, *slot)))
    }

    /// Works out again which laptop is joined to which access point.
    pub(super) fn wifi_update(&mut self) {
        let aps = self.access_points();
        let stations: Vec<(DeviceId, String, String)> = self
            .devices
            .iter()
            .filter_map(|(id, d)| match d {
                Device::Pc(pc) if pc.has_radio() => {
                    Some((*id, pc.wifi.ssid.clone(), pc.wifi.passphrase.clone()))
                }
                _ => None,
            })
            .collect();

        for (id, ssid, passphrase) in stations {
            let here = self.position(id);
            let current = self.wifi_links.get(&id).copied();
            let mut best: Option<(f64, DeviceId)> = None;
            let mut key_wrong = false;
            if !ssid.is_empty() {
                for ap in aps.iter().filter(|a| a.ssid == ssid) {
                    let d = distance(here, ap.pos);
                    let held = current.is_some_and(|c| c.ap == ap.id);
                    let limit = if held { RANGE + STAY_EXTRA } else { RANGE };
                    if d > limit {
                        continue;
                    }
                    if ap.security == Security::Wpa2 && ap.passphrase != passphrase {
                        key_wrong = true;
                        continue;
                    }
                    if !held && self.free_slot(ap).is_none() {
                        continue;
                    }
                    // A laptop that is joined stays with its access point while it can.
                    if held {
                        best = Some((-1.0, ap.id));
                        break;
                    }
                    if best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, ap.id));
                    }
                }
            }
            let wanted = best.map(|(_, ap)| ap);
            let status = if ssid.is_empty() {
                WifiStatus::Off
            } else if wanted.is_some() {
                WifiStatus::Joined
            } else if key_wrong {
                WifiStatus::WrongKey
            } else {
                WifiStatus::NotFound
            };
            if let Some(Device::Pc(pc)) = self.devices.get_mut(&id) {
                pc.wifi.status = status;
            }

            if current.map(|c| c.ap) != wanted {
                if current.is_some() {
                    let why = match status {
                        WifiStatus::WrongKey => "the passphrase does not match",
                        WifiStatus::Off => "no network is chosen",
                        _ => "it is out of range",
                    };
                    self.wifi_leave(id, why);
                }
                if let Some(ap) = wanted {
                    self.wifi_join(id, ap, here, &aps);
                }
            } else if let (Some(c), Some(ap)) = (current, aps.iter().find(|a| Some(a.id) == wanted))
            {
                // Still joined: the signal may have changed as the device moved.
                if let Some(signal) = Signal::at(distance(here, ap.pos)) {
                    if signal != c.signal {
                        if let Some(j) = self.wifi_links.get_mut(&id) {
                            j.signal = signal;
                        }
                        self.push_event(SimEvent::ConfigChanged { device: id });
                        self.push_event(SimEvent::ConfigChanged { device: c.ap });
                    }
                }
            }
        }
        // Access points that were removed or renamed leave their clients without a network.
        let dead: Vec<DeviceId> = self
            .wifi_links
            .iter()
            .filter(|(sid, j)| !self.devices.contains_key(sid) || !self.devices.contains_key(&j.ap))
            .map(|(sid, _)| *sid)
            .collect();
        for sid in dead {
            self.wifi_links.remove(&sid);
        }
    }

    fn wifi_join(&mut self, station: DeviceId, ap: DeviceId, here: (f64, f64), aps: &[ApView]) {
        let Some(view) = aps.iter().find(|a| a.id == ap) else {
            return;
        };
        let Some(slot) = self.free_slot(view) else {
            return;
        };
        let Some(radio) = (match self.devices.get(&station) {
            Some(Device::Pc(pc)) => pc.radio_port(),
            _ => None,
        }) else {
            return;
        };
        let Some(signal) = Signal::at(distance(here, view.pos)) else {
            return;
        };
        self.next_wifi_link += 1;
        let link = WIFI_LINK_BASE + self.next_wifi_link;
        self.links.insert(
            link,
            Link {
                a: (ap, slot),
                b: (station, radio),
                cable: Cable::Straight,
                up: true,
                wireless: true,
                loss: 0,
                delay_us: 0,
                too_long: false,
                seen: 0,
                skip: 0,
                drop: 0,
            },
        );
        self.ports.insert((ap, slot), link);
        self.ports.insert((station, radio), link);
        self.wifi_links.insert(
            station,
            Joined {
                ap,
                slot,
                link,
                signal,
            },
        );
        self.events.push(SimEvent::LinkState { link, up: true });
        let (name, ap_name) = (
            self.devices[&station].name().to_string(),
            self.devices[&ap].name().to_string(),
        );
        self.push_event(SimEvent::Info {
            time_us: self.now,
            text: format!(
                "{name} joined {} through {ap_name}, with a {} signal.",
                view.ssid,
                signal.word()
            ),
        });
        self.tell_link_changed(ap, slot, true);
        self.tell_link_changed(station, radio, true);
        self.push_event(SimEvent::ConfigChanged { device: station });
        self.push_event(SimEvent::ConfigChanged { device: ap });
    }

    fn wifi_leave(&mut self, station: DeviceId, why: &str) {
        let Some(j) = self.wifi_links.remove(&station) else {
            return;
        };
        let radio = match self.devices.get(&station) {
            Some(Device::Pc(pc)) => pc.radio_port(),
            _ => None,
        };
        self.links.remove(&j.link);
        self.ports.remove(&(j.ap, j.slot));
        if let Some(radio) = radio {
            self.ports.remove(&(station, radio));
        }
        self.events.push(SimEvent::LinkState {
            link: j.link,
            up: false,
        });
        let name = self.devices[&station].name().to_string();
        self.push_event(SimEvent::Info {
            time_us: self.now,
            text: format!("{name} left its Wi-Fi network because {why}."),
        });
        self.tell_link_changed(j.ap, j.slot, false);
        if let Some(radio) = radio {
            self.tell_link_changed(station, radio, false);
        }
        self.push_event(SimEvent::ConfigChanged { device: station });
        self.push_event(SimEvent::ConfigChanged { device: j.ap });
    }

    /// What a laptop shows on its Wireless tab.
    pub(super) fn wifi_view(&self, id: DeviceId) -> Option<WifiView> {
        let Some(Device::Pc(pc)) = self.devices.get(&id) else {
            return None;
        };
        if !pc.has_radio() {
            return None;
        }
        let here = self.position(id);
        let mut heard: Vec<(f64, &str, Security)> = Vec::new();
        for (ap_id, d) in &self.devices {
            if let Some((ap, _)) = d.radio() {
                let dist = distance(here, self.position(*ap_id));
                if dist <= RANGE {
                    heard.push((dist, &ap.ssid, ap.security));
                }
            }
        }
        heard.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut networks: Vec<NetworkRow> = Vec::new();
        for (dist, ssid, security) in heard {
            if networks.iter().any(|n| n.ssid == *ssid) {
                continue;
            }
            if let Some(signal) = Signal::at(dist) {
                networks.push(NetworkRow {
                    ssid: ssid.to_string(),
                    security: security.label(),
                    signal,
                });
            }
        }
        let joined = self.wifi_links.get(&id);
        Some(WifiView {
            ssid: pc.wifi.ssid.clone(),
            status: match pc.wifi.status {
                WifiStatus::Off => "off",
                WifiStatus::NotFound => "not_found",
                WifiStatus::WrongKey => "wrong_key",
                WifiStatus::Joined => "joined",
            },
            ap: joined
                .and_then(|j| self.devices.get(&j.ap))
                .map(|d| d.name().to_string()),
            signal: joined.map(|j| j.signal),
            networks,
        })
    }

    /// The laptops joined to an access point.
    pub(super) fn wifi_clients(&self, ap: DeviceId) -> Vec<ClientRow> {
        self.wifi_links
            .iter()
            .filter(|(_, j)| j.ap == ap)
            .filter_map(|(sid, j)| match self.devices.get(sid) {
                Some(Device::Pc(pc)) => Some(ClientRow {
                    name: pc.name.clone(),
                    mac: pc.mac().cisco(),
                    signal: j.signal,
                    address: pc.config().ip.map(|a| a.to_string()).unwrap_or_default(),
                }),
                _ => None,
            })
            .collect()
    }
}
