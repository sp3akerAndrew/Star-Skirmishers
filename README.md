# Star Skirmishers 1.13

A local space duel for one pilot against a CPU or two pilots sharing a keyboard. Build a fleet, choose the lead ship privately and fight up to five standard skirmishes. The first faction selection screen allows both sides to choose the same faction.

There is also a version written in Rust, with the same rules and look. It is described in [RUST.md](RUST.md). The two do not depend on each other, but share the pictures in `art/`. Players of one cannot meet players of the other online. Sullivan's own file, which shows how the game should look and play, is in [prototype/](prototype/README.md).

## Play

Open **Star_Skirmishers_1.13.html** in a modern desktop browser. The standalone file includes the game code, art and sounds. For a source checkout, run `npm ci` and `node build.mjs` from this directory first. Node 22 or newer is recommended. Local play needs no server or account.

Select Local Play, choose an opponent and pick factions. Choose a hull and install at least one weapon. Point Defense is an ability. Select Ready, confirm the lead, then Begin Skirmish. Press Tab for controls. An introductory flight course and Sandbox are also available.

| Action | Pilot 1 | Pilot 2 |
| --- | --- | --- |
| Thrust and turn | W, A, D | Up, Left, Right |
| Weapons in installed order | F, G, H, T | Numpad 4, 5, 6, 8 |
| Abilities in installed order | V, B, C | Numpad 1, 2, 3 |
| Jump with a reserve | 1 | Numpad minus |
| Reverse, with omni thrusters only | S | Down |

- Tap Tab to view or change bindings. Mouse buttons can be bound too. Solo accepts either keyboard layout. Touch buttons cover the standard solo slots. A keyboard is recommended for local duels and extra Sandbox slots.
- In the bay use arrows to browse, Enter to buy and Minus to sell. Select two equipped items of the same kind to swap their keys. Reopening a draft before Begin preserves its undo history.
- Hold Jump for 0.4 seconds to commit. The total escape takes five seconds. Turn opposite your drift and thrust to brake.
- A yellow edge icon marks a nearby offscreen planet or moon. Orange warns of a projected collision within 2.5 seconds. Red means one second or less. The marker points toward the hazard. Look for the pilot label in local play.
- Escape pauses combat or returns from Sandbox to refitting. The backtick key opens the Sandbox pause menu. M toggles effects.
- Local plans, preferences and key bindings depend on browser storage. The game reads older plans when available in the same origin, previews changes and saves new plans separately. Browsers may isolate files opened from different locations. Keep the previous build and its data.

## Source

`shell.html` supplies the canvas and touch controls. `build.mjs` inlines the PNG files in `art`, the sounds in `sound`, the modules in `src` and the online connection into one HTML file. Unused sprite indices are reserved to keep the 1.1 identifiers stable.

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
node tests/lag.mjs
npm install --no-save --package-lock=false @napi-rs/canvas@0.1.100
node tests/flows.cjs
```

The text files under `tests` are recorded simulations. Sides use zero-based indices. For balance runs the specialist is the side opposite pairSide. These small seeded trials are regression checks and starting points for human playtests. Four-player games remain future work.

## Drawing

The canvas asks Chrome to show it without waiting for the rest of the page (`desynchronized` in `src/draw.mjs`), which shortens the time from a key press to its picture. Such a canvas can show half drawn pictures, so each picture is made on a hidden canvas and copied over in one step. Browsers without this setting draw directly, as before.

Menus in which nothing moves are drawn again only after a change (`needsDrawing` in `src/app.mjs`), and the design bay 24 times a second.

## Online play (in development)

`spacetimedb/` holds the SpacetimeDB 2.19 module that runs online duels with the rules in `src/`. `net/` connects the game to it, and `src/online.mjs` holds the online screens. The browser runs the same simulation ahead of the server, so your own ship and shots react at once, and corrects it with every update. Each player has one connection, without confirmed reads, so everything is shown as soon as it happens. The built game plays on the main server, the `star-skirmishers` database on SpacetimeDB Maincloud. Every change to the `multiplayer` branch is also published to https://sp3akerandrew.github.io/Star-Skirmishers/, so players only need that link. To try changes to the module on one computer, install the [SpacetimeDB CLI](https://spacetimedb.com/install), start a local server and leave it running:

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

In PowerShell, run `$env:SS_SERVER='ws://127.0.0.1:3000'` first and then `npm run build`. `SS_DATABASE` sets another database name. A build without `SS_SERVER` uses the main server.

### Bug reports and debug logs

The main menu has a box for bug reports and suggestions, and the switch Allow Debug Logging, which is off until a player turns it on. While it is on, the game sends a log at the end of each fight, online or against the computer: the game keys pressed, the steps they counted for, the server's updates, slow pictures and failed checks. At the top it sums up how smoothly the fight ran (`lag`: the time between pictures, from a key press to its picture, for drawing, and for the server to answer) and on what (`device`: the browser and its main version, the system, the refresh rate, whether a graphics chip draws the page, and whether the canvas skips waiting for the page). `src/feedback.mjs` describes the entries. Reports and logs go to the tables `report` and `debug_log`, which only the owner of the database can read. They hold the time, the text or log, and the version of the game, and not who sent them, pilot names or room codes. The server counts for an hour how much each player has sent, in `sent_count`. As in any SpacetimeDB database, its own history of calls also records the random identity that made each one.

| Limit | Reports | Logs |
|---|---|---|
| Size | 1000 characters | 65536 characters |
| Per player and hour | 5 | 20 |
| Together per hour | 60 | 300 |
| Kept | The newest 5000 | The newest 500, for 30 days |

```sh
spacetime sql star-skirmishers "SELECT at, kind, text, client, version FROM report" -s maincloud
spacetime sql star-skirmishers "SELECT at, client, version, log FROM debug_log" -s maincloud
```

### Finding bugs in online play

Checks in the game and in the module look for things that must never happen, such as a key that stays held, a laser without a fire key or a battery above its limit. A failed check is logged and never stops the fight.

In the game, choose Debug in the match menu. The choice is remembered. It does not change what is sent.

| Level | What it adds |
|---|---|
| Off | Failed checks go to the browser's console, and to the debug log if it is allowed |
| On screen | Shows the delay, the age of the last update, your keys, the server's keys and the last failed check |
| Full | Also writes events to the browser's console |

The module writes to its own log. Each level includes the ones before it.

| Level | What it logs |
|---|---|
| 0 | Failed checks, errors in a fight, stalls and missing keys. The same problem is logged at most every ten seconds, except stalls |
| 1 | Also phases, results, destroyed ships, and players who leave, lose their connection or come back |
| 2 | Also every change of the keys the server uses, with the step, and every batch of keys that was too late. The steps are the same as in the debug log |

The owner of the database reads the log and changes the level while the module runs. Set it back to 0 afterwards.

```sh
spacetime logs star-skirmishers -s maincloud -n 200
spacetime sql star-skirmishers "INSERT INTO debug_setting (id, level) VALUES (0, 2)" -s maincloud
spacetime sql star-skirmishers "DELETE FROM debug_setting" -s maincloud
```

The browser and the server must have the same rules. `node build.mjs` writes a version of the shared files (`catalog`, `fleet`, `combat` and `protocol`) to `src/version.mjs`, and the server refuses players whose version is another one. So after a change to these files, build, commit `src/version.mjs`, publish the module with `--server maincloud` while nobody is playing, and then merge. `node check-server.mjs` tells whether the main server has the same version. The web page is not published until it does.

If a fight falls more than half a second behind, the server writes `FIGHT STALLED` to its log. `spacetime logs star-skirmishers --server maincloud` shows it.

After changing the module's tables, views or reducers, run `npm run bindings`. SpacetimeDB cannot change the nested types of what a player sees (`sight.ts`) in place. Give the table `sighting` a new name when they change, as was done for 1.13. Its rows only last as long as a fight. Test the module with `npm run check` and `npm test` in `spacetimedb/`.
