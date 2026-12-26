//! The only part that other computers can reach. It serves the game page and passes on the two requests
//! that the game makes. Everything else SpacetimeDB offers, such as publishing modules, stays on this computer.

use std::net::{Ipv4Addr, SocketAddr};

use anyhow::{Context, Result};
use axum::{
    body::Body,
    extract::{Request, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    serve::ListenerExt,
    Json, Router,
};
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};

use crate::server::DATABASE;

const GAME: &str = include_str!("../files/game.html");
/// Friends may keep the address, so prefer the same port every time.
const PORT: u16 = 47600;

/// How a battle introduces itself at /lan.json.
#[derive(Clone, Serialize, Deserialize)]
pub struct Card {
    pub app: String,
    pub id: String,
    pub name: String,
}

pub struct Gate {
    pub port: u16,
    task: JoinHandle<()>,
}

impl Gate {
    pub async fn open(listen: Ipv4Addr, server: SocketAddr, card: Card) -> Result<Self> {
        let mut listener = None;
        for port in (PORT..PORT + 20).chain([0]) {
            if let Ok(free) = TcpListener::bind((listen, port)).await {
                listener = Some(free);
                break;
            }
        }
        let listener = listener.context("no network port is free")?;
        let port = listener.local_addr()?.port();
        let listener = listener.tap_io(|stream| {
            let _ = stream.set_nodelay(true);
        });
        let routes = Router::new()
            .route("/", get(|| async { ([(header::CACHE_CONTROL, "no-cache")], Html(GAME)) }))
            .route("/lan.json", get(|| async { Json(card) }))
            .route("/v1/identity/websocket-token", post(forward))
            .route(&format!("/v1/database/{DATABASE}/subscribe"), get(forward))
            .with_state(server);
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, routes).await;
        });
        Ok(Self { port, task })
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn forward(State(server): State<SocketAddr>, request: Request) -> Response {
    pass_on(server, request).await.unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response())
}

async fn pass_on(server: SocketAddr, mut request: Request) -> Result<Response> {
    let stream = TcpStream::connect(server).await?;
    stream.set_nodelay(true)?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(connection.with_upgrades());

    let player = hyper::upgrade::on(&mut request);
    let mut response = sender.send_request(request).await?;
    if response.status() == StatusCode::SWITCHING_PROTOCOLS {
        let server = hyper::upgrade::on(&mut response);
        tokio::spawn(async move {
            if let (Ok(player), Ok(server)) = tokio::join!(player, server) {
                let _ = tokio::io::copy_bidirectional(&mut TokioIo::new(player), &mut TokioIo::new(server)).await;
            }
        });
    }
    Ok(response.map(Body::new))
}
