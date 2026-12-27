//! Finds this computer's address, announces a hosted battle and lists the ones nearby.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, UdpSocket},
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::Result;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::Serialize;

use crate::gate::Card;

const SERVICE: &str = "_starskirmish._tcp.local.";
pub const APP: &str = "star-skirmishers";

/// This computer's addresses on local networks, the one friends most likely need first.
pub fn addresses() -> Vec<Ipv4Addr> {
    // No packet is sent. This only asks which address would be used to reach the internet.
    let main = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()))
        .ok()
        .map(|a| a.ip());
    let mut found: Vec<(bool, bool, Ipv4Addr)> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() => {
                Some((Some(IpAddr::V4(ip)) != main, ip.is_link_local() || is_virtual(&i.name), ip))
            }
            _ => None,
        })
        .collect();
    found.sort();
    // Addresses of virtual machines and dead adapters only confuse, unless there is nothing else.
    let useful = found.iter().any(|(_, odd, _)| !odd);
    found.into_iter().filter(|(_, odd, _)| !(useful && *odd)).map(|(_, _, ip)| ip).collect()
}

fn is_virtual(name: &str) -> bool {
    let name = name.to_lowercase();
    ["vethernet", "virtual", "vmware", "vmnet", "docker", "wsl", "bridge", "utun", "tailscale", "zerotier"].iter().any(|v| name.contains(v))
}

/// The computer's name, which is what friends see in their list.
pub fn computer_name() -> String {
    let name = gethostname::gethostname().to_string_lossy().trim_end_matches(".local").to_string();
    // A service name holds at most 63 bytes.
    let name: String = name.chars().filter(|c| !c.is_control()).take(15).collect();
    if name.is_empty() { "Unnamed computer".into() } else { name }
}

struct Found {
    id: String,
    name: String,
    port: u16,
    addresses: Vec<Ipv4Addr>,
}

#[derive(Serialize)]
pub struct Battle {
    pub id: String,
    pub name: String,
    /// Missing if the battle was announced but does not answer, which usually means a firewall.
    pub address: Option<String>,
}

pub struct Network {
    daemon: ServiceDaemon,
    found: Arc<Mutex<HashMap<String, Found>>>,
}

impl Network {
    pub fn listen() -> Result<Self> {
        let daemon = ServiceDaemon::new()?;
        let events = daemon.browse(SERVICE)?;
        let found = Arc::new(Mutex::new(HashMap::new()));
        let list = found.clone();
        std::thread::spawn(move || {
            while let Ok(event) = events.recv() {
                match event {
                    ServiceEvent::ServiceResolved(info) => {
                        let (Some(id), Some(name)) = (info.get_property_val_str("id"), info.get_property_val_str("name")) else {
                            continue;
                        };
                        let battle = Found {
                            id: id.into(),
                            name: name.chars().take(40).collect(),
                            port: info.get_port(),
                            addresses: info.get_addresses_v4().into_iter().collect(),
                        };
                        list.lock().unwrap().insert(info.get_fullname().into(), battle);
                    }
                    ServiceEvent::ServiceRemoved(_, name) => {
                        list.lock().unwrap().remove(&name);
                    }
                    _ => {}
                }
            }
        });
        Ok(Self { daemon, found })
    }

    /// Returns the name to pass to `withdraw`.
    pub fn announce(&self, card: &Card, port: u16) -> Result<String> {
        let host = format!("star-skirmishers-{}.local.", card.id);
        let properties = [("id", card.id.as_str()), ("name", card.name.as_str())];
        let service = ServiceInfo::new(SERVICE, &format!("{} {}", card.name, card.id), &host, "", port, &properties[..])?.enable_addr_auto();
        let name = service.get_fullname().to_string();
        self.daemon.register(service)?;
        Ok(name)
    }

    pub fn withdraw(&self, name: &str) {
        if let Ok(done) = self.daemon.unregister(name) {
            // Give the goodbye a moment to leave, so that friends' lists update at once.
            let _ = done.recv_timeout(Duration::from_millis(500));
        }
    }

    /// Battles on the network other than `own`, each with an address that answered.
    pub async fn battles(&self, own: Option<&str>) -> Vec<Battle> {
        let announced: Vec<_> = self
            .found
            .lock()
            .unwrap()
            .values()
            .filter(|f| Some(f.id.as_str()) != own)
            .map(|f| (f.id.clone(), f.name.clone(), f.addresses.iter().map(|ip| format!("{ip}:{}", f.port)).collect::<Vec<_>>()))
            .collect();
        let mut checks = tokio::task::JoinSet::new();
        for (id, name, addresses) in announced {
            checks.spawn(async move {
                let mut answers = tokio::task::JoinSet::new();
                for address in addresses {
                    answers.spawn(async move { ask(&address).await.map(|card| (address, card)) });
                }
                let mut address = None;
                while let Some(answer) = answers.join_next().await {
                    if let Ok(Some((at, card))) = answer {
                        if card.id == id {
                            address = Some(at);
                            break;
                        }
                    }
                }
                Battle { id, name, address }
            });
        }
        let mut battles = checks.join_all().await;
        battles.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        battles
    }
}

/// The battle at an address like 192.168.1.20:47600, if there is one.
pub async fn ask(address: &str) -> Option<Card> {
    let http = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(2)).build().ok()?;
    let card: Card = http.get(format!("http://{address}/lan.json")).send().await.ok()?.json().await.ok()?;
    (card.app == APP).then_some(card)
}
