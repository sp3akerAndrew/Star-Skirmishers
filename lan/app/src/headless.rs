//! The app without its window, for the automatic checks.
//!
//!   --headless [--local]   host a battle until the input closes. --local keeps it off the network.
//!   --find                 search for ten seconds and print the battles found

use std::{io::Read, net::Ipv4Addr, sync::Arc, time::Duration};

use crate::{host::Host, network::{self, Network}};

/// Returns false if the app should open normally.
pub fn run() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    if !has("--headless") && !has("--find") {
        return false;
    }
    let runtime = tokio::runtime::Runtime::new().expect("no runtime");
    let result = if has("--find") { runtime.block_on(find()) } else { runtime.block_on(host(has("--local"))) };
    if let Err(error) = result {
        println!("{}", serde_json::json!({ "error": format!("{error:#}") }));
        std::process::exit(1);
    }
    true
}

async fn host(local: bool) -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("star-skirmishers-lan-{}", std::process::id()));
    let (listen, network) = if local { (Ipv4Addr::LOCALHOST, None) } else { (Ipv4Addr::UNSPECIFIED, Some(Arc::new(Network::listen()?))) };
    let hosted = Host::start(&dir, listen, network).await?;
    println!("{}", serde_json::json!({ "id": hosted.card.id, "name": hosted.card.name, "port": hosted.gate.port, "addresses": network::addresses() }));
    tokio::task::spawn_blocking(|| std::io::stdin().read_to_end(&mut Vec::new())).await??;
    drop(hosted);
    let _ = std::fs::remove_dir_all(dir);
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
