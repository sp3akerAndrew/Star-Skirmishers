# Star Skirmishers 1.11

A local space duel for one pilot against a CPU or two pilots sharing a keyboard. Build a fleet, choose the lead ship privately and fight up to five standard skirmishes. The first faction selection screen allows both sides to choose the same faction.

## Play

Open **Star_Skirmishers_1.11.html** in a modern desktop browser. The standalone file includes the game code and art. For a source checkout, run `npm ci` and `node build.mjs` from this directory first. Node 22 or newer is recommended. Local play needs no server or account.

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
- Local plans, preferences and key bindings depend on browser storage. The game reads older plans when available in the same origin, previews changes and saves new plans separately. Browsers may isolate files opened from different locations. Keep the previous build and its data.

## Source

`shell.html` supplies the canvas and touch controls. `build.mjs` inlines the PNG files in `art`, the modules in `src` and the online connection into one HTML file. Unused sprite indices are reserved to keep the 1.1 identifiers stable.

| Module | Responsibility |
| --- | --- |
| catalog, fleet | Four-level equipment definitions, factions, ship stats, draft transactions and fleet purchasing |
| combat, cpu | Fixed 120 Hz simulation, wraparound, forecast, projectiles, replacements and CPU decisions |
| draw, systems | Camera, pixel graphics, warning icons, status panels, effects and sound |
| bay, modes, training, app | Design bay, plans, custom settings, deployments, Academy, controls and match state |

The optional `window.onSkirmishAftermath(seconds)` callback fires once on the first loss. This build leaves the music cue open for the composer.

## Verify

Run these commands from the project directory. The build needs `npm ci` once, and the last test uses one more package. It runs the built HTML with a Canvas implementation and simulated browser input, storage and audio.

```sh
node build.mjs
node tests/rules.mjs
node tests/gravity.mjs
node tests/duels.mjs
node tests/balance.mjs
node tests/restore.mjs
node tests/online.mjs
npm install --no-save --package-lock=false @napi-rs/canvas@0.1.100
node tests/flows.cjs
```

The text files under `tests` are recorded simulations. Sides use zero-based indices. For balance runs the specialist is the side opposite pairSide. These small seeded trials are regression checks and starting points for human playtests. Four-player games remain future work.

## Online play (in development)

`spacetimedb/` holds the SpacetimeDB 2.19 module that runs online duels with the rules in `src/`. `net/` connects the game to it, and `src/online.mjs` holds the online screens. The browser runs the same simulation ahead of the server, so your own ship and shots react at once, and corrects it with every update. Each player has two connections: a fast one for the fight, and one with confirmed reads for destroyed ships. The built game plays on the main server, the `star-skirmishers` database on SpacetimeDB Maincloud. To try changes to the module on one computer, install the [SpacetimeDB CLI](https://spacetimedb.com/install), start a local server and leave it running:

```sh
spacetime start
```

In a second terminal, publish the module and build the game for the local server. Then open the built HTML file in two browser windows and choose Online Duel in both.

```sh
npm ci --prefix spacetimedb
spacetime publish star-skirmishers --server local --module-path spacetimedb
npm ci
SS_SERVER=ws://127.0.0.1:3000 npm run build
```

In PowerShell, run `$env:SS_SERVER='ws://127.0.0.1:3000'` first and then `npm run build`. `SS_DATABASE` sets another database name. A build without `SS_SERVER` uses the main server, so publish the module there with `--server maincloud` before you share a game built with a new `protocol` number. After changing the module's tables, views or reducers, run `npm run bindings`. Test the module with `npm run check` and `npm test` in `spacetimedb/`.

## Private servers (in development)

`lan/` holds a desktop app for Windows and macOS that hosts battles on the local network and over the internet, so that players need no technical setup. It carries the SpacetimeDB server, the module and the game page inside it. Press **Start hosting**, then share the address or QR code. Friends with the app see the battle in their list. Friends without it open the address in a browser.

The SpacetimeDB server listens on the host's own computer only. Other computers reach the small server in `lan/app/src/gate.rs`, which passes on the game page and the player connection and nothing else. Battles are kept in memory and end when the app closes.

**Invite someone over the internet** makes a one-time code for friends elsewhere, who need the app too. [iroh](https://www.iroh.computer) connects the two computers directly if it can, and otherwise through a free public relay. The connection is encrypted between the two apps, reaches only the game, and closes with the battle. The public relays are meant for development and testing, so a wide release needs its own.

To build an installer you need [Rust](https://rustup.rs) and, on Windows, the Visual Studio C++ build tools. Run these commands on the system that the installer is for:

```sh
npm ci
npm ci --prefix spacetimedb
cd lan
npm ci
npm run prepare-files
npm run tauri build
```

The installer is written to `lan/app/target/release/bundle`. `node lan/test/check.mjs <path to the app>` hosts a battle without a window and plays through the start of a match. The **Private server app** workflow does all of this on clean Windows and macOS machines. It does not offer the installers for download.

The installers are not signed, so both systems warn about them. The Windows installer adds a firewall rule that lets computers on the local network reach the app, and the uninstaller removes it. SpacetimeDB has [its own license](https://github.com/clockworklabs/SpacetimeDB/blob/v2.19.0/LICENSE.txt), which comes with the app.
