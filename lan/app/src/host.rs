//! A battle hosted on this computer: the server, the gate in front of it and the announcement.

use std::{net::Ipv4Addr, path::Path, sync::Arc};

use anyhow::Result;

use crate::{
    gate::{Card, Gate},
    internet::Invitation,
    network::{computer_name, Network, APP},
    server::Server,
};

pub struct Host {
    pub card: Card,
    pub invitation: Option<Invitation>,
    pub gate: Gate,
    pub server: Server,
    announced: Option<(Arc<Network>, String)>,
}

impl Host {
    pub async fn start(dir: &Path, listen: Ipv4Addr, network: Option<Arc<Network>>) -> Result<Self> {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
        let card = Card { app: APP.into(), id: format!("{:08x}", u32::from_be_bytes(bytes)), name: computer_name() };
        let server = Server::start(dir).await?;
        let gate = Gate::open(listen, server.address, card.clone()).await?;
        // Friends can still use the address if the announcement fails.
        let announced = network.and_then(|n| n.announce(&card, gate.port).ok().map(|name| (n, name)));
        Ok(Self { card, invitation: None, gate, server, announced })
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        if let Some((network, name)) = self.announced.take() {
            network.withdraw(&name);
        }
    }
}
