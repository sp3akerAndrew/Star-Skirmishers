#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gate;
mod headless;
mod host;
mod network;
mod server;

use std::{net::Ipv4Addr, sync::Arc};

use host::Host;
use network::{Battle, Network};
use serde::Serialize;
use tauri::{async_runtime::Mutex, AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

struct App {
    host: Mutex<Option<Host>>,
    // Missing if the network could not be opened. Hosting and joining by address still work.
    network: Option<Arc<Network>>,
}

/// What the launcher shows while a battle is hosted.
#[derive(Serialize)]
struct Hosted {
    name: String,
    addresses: Vec<String>,
    qr: Option<String>,
}

fn describe(host: &Host) -> Hosted {
    let addresses: Vec<String> = network::addresses().iter().map(|ip| format!("{ip}:{}", host.gate.port)).collect();
    let qr = addresses.first().and_then(|a| {
        let code = qrcode::QrCode::new(format!("http://{a}")).ok()?;
        Some(code.render::<qrcode::render::svg::Color>().min_dimensions(200, 200).build())
    });
    Hosted { name: host.card.name.clone(), addresses, qr }
}

fn readable(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[tauri::command]
async fn start_hosting(app: AppHandle, state: State<'_, App>) -> Result<Hosted, String> {
    let mut hosted = state.host.lock().await;
    if hosted.is_none() {
        let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
        *hosted = Some(Host::start(&dir, Ipv4Addr::UNSPECIFIED, state.network.clone()).await.map_err(readable)?);
    }
    Ok(describe(hosted.as_ref().unwrap()))
}

#[tauri::command]
async fn stop_hosting(state: State<'_, App>) -> Result<(), String> {
    state.host.lock().await.take();
    Ok(())
}

/// The hosted battle, or nothing if there is none. An error means that the server stopped by itself.
#[tauri::command]
async fn hosting(state: State<'_, App>) -> Result<Option<Hosted>, String> {
    let mut hosted = state.host.lock().await;
    if hosted.as_mut().is_some_and(|h| !h.server.is_running()) {
        hosted.take();
        return Err("The game server stopped unexpectedly.".into());
    }
    Ok(hosted.as_ref().map(describe))
}

#[tauri::command]
async fn nearby(state: State<'_, App>) -> Result<Vec<Battle>, String> {
    let Some(network) = &state.network else {
        return Err("This computer could not search the network.".into());
    };
    let own = state.host.lock().await.as_ref().map(|h| h.card.id.clone());
    Ok(network.battles(own.as_deref()).await)
}

/// Opens the game in its own window, on the hosted battle or on one at an address.
#[tauri::command]
async fn play(app: AppHandle, state: State<'_, App>, address: Option<String>) -> Result<(), String> {
    let address = match address {
        None => {
            let hosted = state.host.lock().await;
            format!("127.0.0.1:{}", hosted.as_ref().ok_or("No battle is open.")?.gate.port)
        }
        Some(typed) => {
            let typed = typed.trim().trim_start_matches("http://").trim_end_matches('/');
            let address = if typed.contains(':') { typed.to_string() } else { format!("{typed}:47600") };
            if network::ask(&address).await.is_none() {
                return Err(format!("No battle answered at {address}. Check the address, and that both computers are on the same network."));
            }
            address
        }
    };
    let url = format!("http://{address}/").parse().map_err(|_| "That is not an address.")?;
    if let Some(open) = app.get_webview_window("game") {
        open.navigate(url).map_err(|e| e.to_string())?;
        return open.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, "game", WebviewUrl::External(url))
        .title("Star Skirmishers")
        .inner_size(1280.0, 720.0)
        .min_inner_size(640.0, 360.0)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn quit(app: AppHandle, state: State<'_, App>) -> Result<(), String> {
    state.host.lock().await.take();
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn license() -> &'static str {
    include_str!("../files/SpacetimeDB-LICENSE.txt")
}

fn main() {
    if headless::run() {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            app.manage(App { host: Mutex::new(None), network: Network::listen().ok().map(Arc::new) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![start_hosting, stop_hosting, hosting, nearby, play, quit, license])
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                // While a battle is open or opening, the launcher asks first.
                if app.state::<App>().host.try_lock().map_or(true, |h| h.is_some()) {
                    api.prevent_close();
                    let _ = window.set_focus();
                    let _ = app.emit_to("main", "confirm-quit", ());
                } else {
                    app.exit(0);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| {
            // Covers the ways out that skip the launcher, such as Quit in the macOS menu.
            if let tauri::RunEvent::Exit = event {
                if let Ok(mut hosted) = app.state::<App>().host.try_lock() {
                    hosted.take();
                }
            }
        });
}
