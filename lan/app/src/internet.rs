//! Lets friends on the internet reach a hosted battle, with iroh. The two computers connect to each other directly
//! if their networks allow it, and through a public relay that cannot read the traffic if not.
//!
//! The invite code holds a new key and a secret made for this one battle. Guests can reach the gate and nothing else.

use std::{net::Ipv4Addr, sync::Arc, time::Duration};

use anyhow::{bail, Context, Result};
use data_encoding::BASE32_NOPAD;
use iroh::{
    endpoint::{default_relay_mode, presets, Connection},
    Endpoint, EndpointAddr, EndpointId, RelayUrl,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Mutex,
    task::JoinHandle,
    time::timeout,
};

const PROTOCOL: &[u8] = b"star-skirmishers/1";
const PREFIX: &str = "ss1";
type Secret = [u8; 16];

/// An endpoint with a new key. Nothing about it is published anywhere. Only the relay knows that it exists.
async fn endpoint(protocols: Vec<Vec<u8>>, relay_only: bool) -> Result<Endpoint> {
    let mut builder = Endpoint::builder(presets::Minimal).relay_mode(default_relay_mode()).alpns(protocols);
    if relay_only {
        builder = builder.clear_ip_transports();
    }
    Ok(builder.bind().await?)
}

fn write_code(id: EndpointId, secret: &Secret, relay: &RelayUrl) -> String {
    let bytes = [id.as_bytes().as_slice(), secret, relay.to_string().as_bytes()].concat();
    format!("{PREFIX}{}", BASE32_NOPAD.encode(&bytes).to_lowercase())
}

fn read_code(code: &str) -> Option<(EndpointAddr, Secret)> {
    // Chat apps may break a long code into lines.
    let code: String = code.split_whitespace().collect();
    let bytes = BASE32_NOPAD.decode(code.strip_prefix(PREFIX)?.to_uppercase().as_bytes()).ok()?;
    let (id, rest) = bytes.split_first_chunk::<32>()?;
    let (secret, relay) = rest.split_first_chunk::<16>()?;
    let relay: RelayUrl = std::str::from_utf8(relay).ok()?.parse().ok()?;
    Some((EndpointAddr::new(EndpointId::from_bytes(id).ok()?).with_relay_url(relay), *secret))
}

/// Tells a code from an address.
pub fn is_code(typed: &str) -> bool {
    let typed = typed.trim();
    typed.starts_with(PREFIX) && !typed.contains(['.', ':'])
}

/// Closes the endpoint when dropped, which disconnects everyone who came through it.
struct Open {
    endpoint: Endpoint,
    task: JoinHandle<()>,
    runtime: tokio::runtime::Handle,
}

impl Drop for Open {
    fn drop(&mut self) {
        self.task.abort();
        let endpoint = self.endpoint.clone();
        self.runtime.spawn(async move { endpoint.close().await });
    }
}

/// The host's side.
pub struct Invitation {
    pub code: String,
    _open: Open,
}

impl Invitation {
    pub async fn open(gate: u16) -> Result<Self> {
        let endpoint = endpoint(vec![PROTOCOL.to_vec()], false).await?;
        timeout(Duration::from_secs(15), endpoint.online()).await.context("no relay answered. Check your internet connection")?;
        let address = endpoint.addr();
        let relay = address.relay_urls().next().context("no relay was found")?;
        let mut secret = Secret::default();
        getrandom::fill(&mut secret).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
        let code = write_code(endpoint.id(), &secret, relay);

        let door = endpoint.clone();
        let task = tokio::spawn(async move {
            while let Some(incoming) = door.accept().await {
                tokio::spawn(async move {
                    if let Ok(connection) = incoming.await {
                        welcome(connection, secret, gate).await;
                    }
                });
            }
        });
        Ok(Self { code, _open: Open { endpoint, task, runtime: tokio::runtime::Handle::current() } })
    }
}

/// Every stream starts with the secret and then belongs to one connection to the gate.
async fn welcome(connection: Connection, secret: Secret, gate: u16) {
    while let Ok((send, mut receive)) = connection.accept_bi().await {
        let connection = connection.clone();
        tokio::spawn(async move {
            let mut given = Secret::default();
            let read = timeout(Duration::from_secs(10), receive.read_exact(&mut given)).await;
            if !matches!(read, Ok(Ok(_))) || given != secret {
                connection.close(1u32.into(), b"wrong code");
                return;
            }
            if let Ok(gate) = TcpStream::connect((Ipv4Addr::LOCALHOST, gate)).await {
                join_up(gate, send, receive).await;
            }
        });
    }
}

async fn join_up(mut local: TcpStream, send: iroh::endpoint::SendStream, receive: iroh::endpoint::RecvStream) {
    let _ = local.set_nodelay(true);
    let _ = tokio::io::copy_bidirectional(&mut local, &mut tokio::io::join(receive, send)).await;
}

/// The friend's side: a port on their own computer that leads to the battle.
pub struct Guest {
    pub port: u16,
    way: Arc<Way>,
    _open: Open,
}

struct Way {
    endpoint: Endpoint,
    host: EndpointAddr,
    secret: Secret,
    connection: Mutex<Option<Connection>>,
}

impl Way {
    /// The open connection, or a new one if it was lost.
    async fn connection(&self) -> Result<Connection> {
        let mut current = self.connection.lock().await;
        if let Some(open) = current.as_ref().filter(|c| c.close_reason().is_none()) {
            return Ok(open.clone());
        }
        let Ok(answer) = timeout(Duration::from_secs(20), self.endpoint.connect(self.host.clone(), PROTOCOL)).await else {
            bail!("the host did not answer. The code may be old, or their battle closed");
        };
        let connection = answer.context("the host could not be reached")?;
        *current = Some(connection.clone());
        Ok(connection)
    }

    async fn enter(&self, player: TcpStream) -> Result<()> {
        let (mut send, receive) = self.connection().await?.open_bi().await?;
        send.write_all(&self.secret).await?;
        join_up(player, send, receive).await;
        Ok(())
    }
}

impl Guest {
    /// `relay_only` is for the checks. It acts like a network that allows no direct connection.
    pub async fn join(code: &str, relay_only: bool) -> Result<Self> {
        let (host, secret) = read_code(code).context("this invite code is not complete. Copy all of it")?;
        let endpoint = endpoint(vec![], relay_only).await?;
        let way = Arc::new(Way { endpoint: endpoint.clone(), host, secret, connection: Mutex::new(None) });
        way.connection().await?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let entry = way.clone();
        let task = tokio::spawn(async move {
            while let Ok((player, _)) = listener.accept().await {
                let way = entry.clone();
                tokio::spawn(async move { way.enter(player).await });
            }
        });
        Ok(Self { port, way, _open: Open { endpoint, task, runtime: tokio::runtime::Handle::current() } })
    }

    /// Whether the game's traffic goes straight to the host and not through a relay.
    pub async fn is_direct(&self) -> bool {
        self.way.connection.lock().await.as_ref().is_some_and(|c| c.paths().iter().any(|p| p.is_selected() && p.is_ip()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_survive_a_chat_app() {
        let id = iroh::SecretKey::from_bytes(&[7; 32]).public();
        let relay: RelayUrl = "https://relay.example.com/".parse().unwrap();
        let code = write_code(id, &[9; 16], &relay);
        assert!(is_code(&code));
        let (address, secret) = read_code(&format!(" {}\n{} ", &code[..40], &code[40..])).unwrap();
        assert_eq!((address.id, secret), (id, [9; 16]));
        assert_eq!(address.relay_urls().next(), Some(&relay));
        assert!(read_code(&code[..60]).is_none());
        assert!(!is_code("192.168.1.20:47600"));
    }
}
