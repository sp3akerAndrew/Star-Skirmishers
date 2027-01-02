# Star Skirmishers 1.131 in Rust

The whole game rewritten in Rust: two clients, one with [Bevy](https://bevy.org/) and one without, the server as a SpacetimeDB module, and one crate of rules that all use. The client without Bevy is the one for browsers, and the Bevy one is a desktop program. The JavaScript version is in the main folder of this repository, described in [README.md](README.md), and Sullivan's prototype, which shows how the game should look and play, is in [`prototype/`](prototype/README.md).

Play the browser client at https://sp3akerandrew.github.io/Star-Skirmishers/rust/. Its server is the database `star-skirmishers-rust` on Maincloud. The JavaScript game has a page and a database of its own, so players of the two cannot meet.

## Play

```powershell
./scripts/play.ps1
```

This starts a SpacetimeDB server for this game alone, publishes the module to it, and opens the game at http://127.0.0.1:3180/light.html. Open that address in a second window to play against yourself online. Each tab is a player of its own. The desktop program can play against the browser client. If something is not built yet, it is built first, which takes about 20 minutes the first time and half a minute after changes to the client.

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
| `crates/game` | Everything that both clients share: screens, drawing into a list of triangles, keys, sound and the connection |
| `crates/client` | Shows the game with Bevy 0.20, in the browser (WebAssembly and WebGL 2) and as a desktop program |
| `crates/light` | Shows the game without Bevy, in the browser only: the page, the input and WebGL 2 through `web-sys` |
| `crates/parity` | Lets the rules in Sullivan's prototype check the Rust ones, step by step |
| `crates/serve` | A tiny web server for `dist/`, open to this computer only |

In `crates/game`, `canvas.rs` is a small painter that turns rectangles, pictures and text into one list of triangles for each frame. `draw.rs`, `effects.rs`, `bay.rs`, `modes.rs`, `training.rs` and `online.rs` draw with it like the original modules drew on their canvas. `net.rs` holds the connection. In `crates/client`, `show.rs` makes a Bevy mesh from the triangles. In `crates/light`, `gpu.rs` hands them to WebGL as they are, in one call.

| Script | What it does |
| --- | --- |
| `play.ps1` | Everything below, as far as needed |
| `play.ps1 -Lan` | The same, and lets phones in the same private network play the version without Bevy, at the address that it prints. `lan.mjs` passes on only the game's own connection. Needs Node, and Windows Firewall has to allow it |
| `play.ps1 -Stall` | The same, and opens a page that gets you into an online fight against a simple opponent. Its buttons stop your connection for a while, to see what the game does then. `stall.mjs` is the server in between. Needs Node |
| `play.ps1 -Updates 60` | The same, with another number of updates a second, see [below](#updates-a-second). `publish.ps1` has the same switch |
| `build-web.ps1` | Builds the browser client into `dist/`. `-Bevy` also builds the Bevy client for the browser, to compare them. `-Public` builds the browser client for the web page into `dist/public` |
| `server.ps1` | Runs SpacetimeDB on port 3100 with its data in `data/` |
| `pack-sounds.mjs` | Takes the recorded sounds out of Sullivan's prototype and puts them into `crates/game/sounds.bin`. Run it when a new version arrives |
| `publish.ps1` | Builds the module and publishes it to that server, always by its address |

The desktop program is `cargo run -p client --profile web -j 4`. It makes its own sounds with the formulas that browsers use, in `mixer.rs`. `--server=` and `--db=` choose another server, like `?server=` and `?db=` in the browser.

## When keys seem late

Add `?speed` to the address of the browser client. A box then shows the graphics card, the time between two pictures and the time from a key press to its picture. If the card is called SwiftShader or Microsoft Basic Render Driver, the browser has no graphics card to use. The client then draws with the processor instead of WebGL, at 1280x720 (`paint.rs`).

With a graphics card, the canvas goes to the screen without waiting for the rest of the page (`desynchronized` in `gpu.rs`). Measured on the real screen of a laptop with a Ryzen 5 3500U in Chrome, from sending the key to the turned ship: about 16 ms, instead of 77 ms without it. Without a graphics card it is about 50 ms in both versions. The box cannot see this difference, because the browser reports the time of the page and not of the canvas. Such a canvas would also show half drawn pictures, so each picture is made out of sight first.

## Updates a second

The server plays a fight on and tells both players about it 30 times a second. The owner of a server can choose another number, from 10 to 120. More would change nothing, because the rules have 120 steps a second. `play.ps1` and `publish.ps1` give a new server of your own 120. The Maincloud server keeps the usual 30 as long as nobody writes to its table `server_setting`, because it is paid for by use.

```powershell
spacetime sql star-skirmishers-rust --server http://127.0.0.1:3100 "INSERT INTO server_setting (id, updates) VALUES (0, 120)"
spacetime sql star-skirmishers-rust --server http://127.0.0.1:3100 "UPDATE server_setting SET updates = 60 WHERE id = 0"
```

A new number counts from the next fight or replacement ship on. The number is a goal and not an exact limit. Clients read it from `server_info` and follow it: at 120 they send the keys of each step at once instead of four steps together, and let them arrive 2 steps before their time instead of 8. Without that, a faster server alone gains almost nothing. Above 30, arriving keys also move the fight on, because SpacetimeDB's timer comes only about 70 times a second on Windows (`queue_keys` in `fight.rs`).

Measured on a Ryzen 5 3500U, with the server and the players on the same computer and 60 pictures a second. The first four lines are the average time from a turn key to the other player's picture. In the browser it counts once the turn is 2 degrees wide:

| Updates a second | 30 | 60 | 120 |
| --- | --- | --- | --- |
| Same computer | 130 ms | 74 ms | 56 ms |
| Same computer, two browser rust clients in Chrome | 143 ms | 89 ms | 70 ms |
| Slow home network, 20 ms there and back | 160 ms | 101 ms | 89 ms |
| Internet, 60 ms there and back | 182 ms | 137 ms | 117 ms |
| Server, one match, share of one processor core | 14 % | 17 % | 28 % |
| Server, eight matches | 68 % | 117 % | 134 % |
| Sent to each player | 17 KB/s | 34 KB/s | 61 KB/s |
| Written to the server's disk for each match | 90 KB/s | 180 KB/s | 300 KB/s |

No keys came too late in any of these. To measure again: `cargo run -p game --release --features measure --example relay -- --server=http://127.0.0.1:3100 --matches=8`, see `relay.rs`. The networks were simulated.

## Reports and debug logs

The main menu has "Bugs + suggestions" and the switch "Allow debug logging", which is off at first. While it is on, the client keeps a log of each fight, online or on this device, and sends it when the fight ends. The log holds the keys by what they do, turns, picture times and the steps of the server. To find lag, it also sums up the time between pictures, from a key press to its picture and of the round trips to the server, and names the browser with its main version, the system, the rate of the screen, and whether a graphics chip and the direct canvas are in use. It holds no pilot names, no room code and no typed text. The JavaScript version uses the same names. Practice and lessons are not logged.

When the server's news stops for a second in an online fight, the game says so, and once the connection works again it skips the old news and goes on with the current one (`stall.rs`). The log gets one row when that starts and one when it ends: how long it took, how much was skipped, whether pictures kept coming, and whether the computer was offline. While it lasts, a client that keeps a log also asks the page's own web site and the game server for an answer, to tell a dead network from a server that cannot be reached.

Both go to private tables, which only the owner of the database can read:

```powershell
spacetime --config-path $env:LOCALAPPDATA\SpacetimeDB\config\maincloud.toml sql star-skirmishers-rust --server maincloud "select id, at, kind, text, client, version from report"
spacetime --config-path $env:LOCALAPPDATA\SpacetimeDB\config\maincloud.toml sql star-skirmishers-rust --server maincloud "select at, client, version, log from debug_log"
```

A row does not say who sent it. `sender` counts what each player sent, for the limits in `reports.rs`, and forgets it after an hour. SpacetimeDB's own history of calls still has the random id of the player. Logs are deleted after 30 days.

## Publishing

Only do this while nobody plays. Clients with other rules than the server are refused, so publish the server and the page one right after the other.

1. Build the module like `publish.ps1` does, and publish it with `--server maincloud` and the login of the owner. A change to what a table holds may need new tables or deleting the data. A change to `sight.rs` does not, because snapshots are stored as bytes.
2. Run `build-web.ps1 -Public` and commit the four files in `dist/public` to the branch `rust-page` of the fork. That branch holds nothing else.
   A page that asks for something the server does not have yet, such as `updates` in `server_info`, cannot connect. So the server always comes first.
3. Start the workflow "Web page" on the branch `multiplayer`. It publishes both pages together.

## Differences from the JavaScript version

- The rules give the same results to the last bit, including the random numbers and the sine and cosine.
- The version of the rules is a number made from the source of `crates/shared` at every build. There is no file to commit.
- On an 8-core Windows computer, with the server and the simulated players on the same machine, one server tick took about 0.9 ms instead of 1.8 ms. With one simple ship on each side, 48 matches at once kept (nearly) all 30 updates a second. The JavaScript module kept them with 16 matches, dropped to about 29 with 20, and to about 26 with 24.
- The desktop program draws with DirectX 12 on Windows, because an older AMD Vulkan driver showed only a white window. `WGPU_BACKEND` chooses another one.
- Fights are saved and sent as compact bytes instead of JSON and lists of columns.
- Some tables have clearer names: `match` is `room`, and `sim_state` is `checkpoint`. A player's losses are part of the snapshot.
- The game is several files instead of one HTML file, about 36 MB with Bevy and 4.9 MB without, 1.9 MB of it sound. It cannot be opened from disk without a web server.
- The rules cost less processor time. Drawing costs more with Bevy and less without it. See the next section.

## Time for each frame

Version 1.13 of all programs on a Ryzen 5 3500U with a Vega 8, drawing 1920x1080 at 60 frames a second. "Original" is Sullivan's file. The first five lines come from three whole fights between computer pilots, the same in all four:

| | Original | JavaScript | Browser rust client | Bevy, desktop |
| --- | --- | --- | --- | --- |
| Processor time for each frame, all processes | 7.9 ms | 6.7 ms | 3.5 ms | 2.5 ms |
| The game's own code | 1.2 ms | 1.4 ms | 0.4 ms | 2.2 ms |
| Longest time between two frames | 22 ms | 20 ms | 21 ms | 19 ms |
| Frames over 25 ms, of about 4,560 | 0 | 0 | 0 | 0 |
| Highest frame rate | 469 | 504 | 1,304 | 329 |
| Key press to the real screen, median | 42 ms | 34 ms | 17 ms | 66 ms |
| Main menu, processor time each second | 381 ms | 313 ms | 206 ms | 134 ms |
| Design bay, not touched | 259 ms | 191 ms | 210 ms | 141 ms |
| Design bay, in use | 300 ms | 224 ms | 220 ms | 140 ms |
| Until the menu shows, from this computer | 0.47 s | 0.49 s | 0.35 s | 1.5 s |
| The same at 50 Mbit/s | 0.71 s | 0.83 s | 0.59 s | |
| Download, compressed | 2.3 MB | 2.3 MB | 2.9 MB, 1.3 MB of it before the menu | 17.6 MB |

For the highest frame rate, Chrome ran without its limit and without the low delay canvas. For the key press, the browsers got keys from Chrome's debugging interface and the desktop client got window messages, so these two ways are not quite the same.

The game's code in JavaScript only lists what to draw. The browser draws it afterwards, so only the first line shows that work. More optimizing (thin LTO, one codegen unit, SIMD and `wasm-opt -O3`) did not make Bevy's browser version faster. The version without Bevy uses the `light` profile.

To measure again, build with `--features measure` and start with `--bench=local --out=times.json`, or `?bench=local` in the browser. `--from=2` or `&from=2` starts with the third fight. See `measure.rs`. `NO_VSYNC=1` lets the desktop program draw more pictures than the screen shows.

`trim.rs` turns off the parts of Bevy that the game does not use: 3D, sprites, tile maps, statistics, and a second drawing pass for colors with more bits than the screen has. In the three fights at 1920x1080 on a Ryzen 5 3500U this raised the pictures per second from 225 to about 300 on one core, and from 253 to about 310 with `--features threads`. The graphics chip is then busy all the time. Locking the program to one core makes no difference. To use one of these parts later, delete its line in `trim.rs`. With `--features measure`, `NO_TRIM=1` runs with all of Bevy, and `STILLS=folder` saves pictures that should be the same in two builds. `--features profile` lists the time of every system.

## Verify

```powershell
cargo test -p shared
cargo test -p module
cargo test -p game --profile web
cargo build -p parity --release --target wasm32-unknown-unknown
node crates/parity/check.mjs
```

The last command plays the same fights with the rules in Sullivan's file, `prototype/Star_Skirmishers.html`, and with the Rust rules and compares every ship, shot and rock after each step. The first three commands need nothing but Rust.
