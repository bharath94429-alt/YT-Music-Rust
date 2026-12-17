use anyhow::Result;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CastProtocol {
    Chromecast,
    AirPlay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSpeaker {
    pub id: String,
    pub name: String,
    pub protocol: CastProtocol,
    pub host: String,
    pub port: u16,
    pub addresses: Vec<IpAddr>,
    pub model: Option<String>,
}

pub fn discover_speakers(timeout: Duration) -> Result<Vec<NetworkSpeaker>> {
    let mdns = ServiceDaemon::new()?;
    let cast_rx = mdns.browse("_googlecast._tcp.local.")?;
    let airplay_rx = mdns.browse("_airplay._tcp.local.")?;

    let mut found: HashMap<String, NetworkSpeaker> = HashMap::new();
    let deadline = std::time::Instant::now() + timeout;

    while std::time::Instant::now() < deadline {
        if let Ok(ServiceEvent::ServiceResolved(info)) =
            cast_rx.recv_timeout(Duration::from_millis(40))
        {
            let fn_prop = info
                .get_property_val_str("fn")
                .unwrap_or_else(|| info.get_fullname())
                .to_string();
            let id = info
                .get_property_val_str("id")
                .unwrap_or_else(|| info.get_fullname())
                .to_string();
            let model = info.get_property_val_str("md").map(str::to_string);
            let addresses: Vec<IpAddr> = info.get_addresses().iter().map(|ip| ip.to_ip_addr()).collect();
            if !addresses.is_empty() {
                found.insert(
                    format!("cast:{id}"),
                    NetworkSpeaker {
                        id: format!("cast:{id}"),
                        name: fn_prop,
                        protocol: CastProtocol::Chromecast,
                        host: info.get_hostname().to_string(),
                        port: info.get_port(),
                        addresses,
                        model,
                    },
                );
            }
        }
        if let Ok(ServiceEvent::ServiceResolved(info)) =
            airplay_rx.recv_timeout(Duration::from_millis(40))
        {
            let addresses: Vec<IpAddr> = info.get_addresses().iter().map(|ip| ip.to_ip_addr()).collect();
            if !addresses.is_empty() {
                let name = info
                    .get_fullname()
                    .trim_end_matches("._airplay._tcp.local.")
                    .to_string();
                let id = format!("airplay:{}", info.get_fullname());
                found.insert(
                    id.clone(),
                    NetworkSpeaker {
                        id,
                        name,
                        protocol: CastProtocol::AirPlay,
                        host: info.get_hostname().to_string(),
                        port: info.get_port(),
                        addresses,
                        model: info.get_property_val_str("model").map(str::to_string),
                    },
                );
            }
        }
    }

    let _ = mdns.shutdown();
    let mut list: Vec<NetworkSpeaker> = found.into_values().collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}
