# Star Skirmishers 1.11 in Rust

The whole game rewritten in Rust: the client with [Bevy](https://bevy.org/), the server as a SpacetimeDB module, and one crate of rules that both use. It is a local copy for trying out. Nothing here publishes to Maincloud or to the web page. The JavaScript original is in `js/` for comparison.

## Play

```powershell
./scripts/play.ps1
```

This starts a SpacetimeDB server for this game alone, publishes the module to it, and opens the game at http://127.0.0.1:3180/. Open that address in a second window to play against yourself online. Each tab is a player of its own. If something is not built yet, it is built first, which takes about 20 minutes the first time and half a minute after changes to the client.

Select Local Play, choose an opponent and pick factions. Choose a hull and install at least one weapon. Point Defense is an ability. Select Ready, confirm the lead, then Begin Skirmish. Press Tab for controls. An introductory flight course and Sandbox are also available.

| Action | Pilot 1 | Pilot 2 |
| --- | --- | --- |
| Thrust and turn | W, A, D | Up, Left, Right |
| Weapons in installed order | F, G, H, T | Numpad 4, 5, 6, 8 |
| Abilities in installed order | V, B, C | Numpad 1, 2, 3 |
| Jump with a reserve | 1 | Numpad minus |

- Tap Tab to view or change bindings. Solo accepts either keyboard layout. Touch buttons cover the standard solo slots. A keyboard is recommended for local duels and extra Sandbox slots.
- In the bay use arrows to browse, Enter to buy and Minus to sell. Select two equipped items of the same kind to swap their keys. Reopening a draft before Begin preserves its undo history.
- Hold Jump for 0.4 seconds to commit. The total escape takes five seconds. Turn opposite your drift and thrust to brake.
- A yellow edge icon marks a nearby offscreen planet or moon. Orange warns of a projected collision within 2.5 seconds. Red means one second or less. The marker points toward the hazard. Look for the pilot label in local play.
- Escape pauses combat or returns from Sandbox to refitting. The backtick key opens the Sandbox pause menu. M toggles effects.
- Plans, preferences and key bindings are kept by the browser for this address. Those from the JavaScript version's page do not appear here.

## Source

| Crate | Responsibility |
| --- | --- |
| `crates/shared` | The rules: equipment, factions, fleets, the 120 Hz simulation, the computer pilot, and what a player may see of a fight. No Bevy and no SpacetimeDB |
| `crates/module` | The SpacetimeDB 2.19 module: rooms, seats, fleets, fights and their timer |
| `crates/client` | The game in Bevy 0.20, for the browser (WebAssembly and WebGL 2) and as a desktop program |
| `crates/parity` | Lets the JavaScript rules check the Rust ones, step by step |
| `crates/serve` | A tiny web server for `dist/`, open to this computer only |

In the client, `canvas.rs` is a small painter that turns rectangles, pictures and text into one Bevy mesh for each frame. `draw.rs`, `effects.rs`, `bay.rs`, `modes.rs`, `training.rs` and `online.rs` draw with it like the original modules drew on their canvas. `net.rs` holds the connection.

| Script | What it does |
| --- | --- |
| `play.ps1` | Everything below, as far as needed |
| `build-web.ps1` | Builds the browser version into `dist/` |
| `server.ps1` | Runs SpacetimeDB on port 3100 with its data in `data/` |
| `publish.ps1` | Builds the module and publishes it to that server, always by its address |

The desktop program is `cargo run -p client --profile web -j 4`. It makes its own sounds with the formulas that browsers use, in `mixer.rs`. `--server=` and `--db=` choose another server, like `?server=` and `?db=` in the browser.

## Differences from the JavaScript version

- The rules give the same results to the last bit, including the random numbers and the sine and cosine.
- The version of the rules is a number made from the source of `crates/shared` at every build. There is no file to commit.
- On an 8-core Windows computer, with the server and the simulated players on the same machine, one server tick took about 0.9 ms instead of 1.8 ms. With one simple ship on each side, 48 matches at once kept (nearly) all 30 updates a second. The JavaScript module kept them with 16 matches, dropped to about 29 with 20, and to about 26 with 24.
- The desktop program draws with DirectX 12 on Windows, because an older AMD Vulkan driver showed only a white window. `WGPU_BACKEND` chooses another one.
- Fights are saved and sent as compact bytes instead of JSON and lists of columns.
- Some tables have clearer names: `match` is `room`, and `sim_state` is `checkpoint`. A player's losses are part of the snapshot.
- The game is several files with a download of about 33 MB, instead of one HTML file. It cannot be opened from disk without a web server.
- Drawing costs more processor time, and the rules cost less. See the next section.

## Time for each frame

Three whole fights between computer pilots, 60 frames a second at 1920x1080 on an 8-core Windows computer with a Vega 8. Milliseconds for each frame, on average:

| Step | Desktop | Browser | JavaScript |
| --- | --- | --- | --- |
| Rules and pilots | 0.02 | 0.05 | 0.24 |
| Building the picture, with effects | 0.58 | 0.94 | 1.27 |
| Bevy's own bookkeeping | 0.51 | 1.22 | |
| Uploading the picture | 1.01 | 1.20 | |
| Handing it to the graphics card | 1.11 | 1.28 | |
| The game in all | 3.2 | 4.7 | 1.5 |
| Processor time of all processes, with the browser's own | 3.6 | 13.0 | 8.8 |

The game's code in JavaScript only lists what to draw. The browser draws it afterwards, outside these steps, which only the last line shows. All Rust numbers come from the `web` profile. More optimizing (thin LTO, one codegen unit, SIMD and `wasm-opt -O3`) did not make the browser version faster.

To measure again, build with `--features measure` and start with `--bench=local --out=times.json`, or `?bench=local` in the browser. See `measure.rs`.

## Verify

```powershell
cargo test -p shared
cargo test -p module
cargo test -p client --profile web
cargo build -p parity --release --target wasm32-unknown-unknown
node crates/parity/check.mjs
```

The last command plays the same fights in both versions and compares every ship, shot and rock after each step. The first three commands need nothing but Rust.
