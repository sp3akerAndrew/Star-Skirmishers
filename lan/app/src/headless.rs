//! The app without its window, for the automatic checks.
//!
//!   --headless [--local]   host a battle until the input closes. --local keeps it off the network.
//!   --headless --invite    also let players in over the internet, and print the code
//!   --join <code> [--relay]  follow a code and print the local port that leads to the battle
//!   --find                 search for ten seconds and print the battles found

use std::{io::Read, net::Ipv4Addr, sync::Arc, time::Duration};

use crate::{host::Host, internet::{Guest, Invitation}, network::{self, Network}};

/// Returns false if the app should open normally.
pub fn run() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let code = args.iter().position(|a| a == "--join").and_then(|i| args.get(i + 1));
    if !has("--headless") && !has("--find") && code.is_none() {
        return false;
    }
    let runtime = tokio::runtime::Runtime::new().expect("no runtime");
    let result = if let Some(code) = code {
        runtime.block_on(join(code, has("--relay")))
    } else if has("--find") { 
        runtime.block_on(find())
    } else {
        runtime.block_on(host(has("--local"), has("--invite")))
    };
    if let Err(error) = result {
        println!("{}", serde_json::json!({ "error": format!("{error:#}") }));
        std::process::exit(1);
    }
    true
}

async fn host(local: bool, invite: bool) -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("star-skirmishers-private-server-{}", std::process::id()));
    let (listen, network) = if local { (Ipv4Addr::LOCALHOST, None) } else { (Ipv4Addr::UNSPECIFIED, Some(Arc::new(Network::listen()?))) };
    let mut hosted = Host::start(&dir, listen, network).await?;
    if invite {
        hosted.invitation = Some(Invitation::open(hosted.gate.port).await?);
    }
    let code = hosted.invitation.as_ref().map(|i| &i.code);
    println!("{}", serde_json::json!({ "id": hosted.card.id, "name": hosted.card.name, "port": hosted.gate.port, "addresses": network::addresses(), "invite": code }));
    tokio::task::spawn_blocking(|| std::io::stdin().read_to_end(&mut Vec::new())).await??;
    drop(hosted);
    let _ = std::fs::remove_dir_all(dir);
    Ok(())
}

async fn join(code: &str, relay_only: bool) -> anyhow::Result<()> {
    let guest = Guest::join(code, relay_only).await?;
    // A direct path is found within the first seconds, if there is one.
    tokio::time::sleep(Duration::from_secs(5)).await;
    println!("{}", serde_json::json!({ "port": guest.port, "direct": guest.is_direct().await }));
    tokio::task::spawn_blocking(|| std::io::stdin().read_to_end(&mut Vec::new())).await??;
    Ok(())
}

async fn find() -> anyhow::Result<()> {
    let network = Network::listen()?;
    let mut battles = Vec::new();
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        battles = network.battles(None).await;
        if battles.iter().any(|b| b.address.is_some()) {
            break;
        }
    }
    println!("{}", serde_json::to_string(&battles)?);
    Ok(())
}
