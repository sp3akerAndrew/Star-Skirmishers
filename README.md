# Star Skirmishers 1.11

A local space duel for one pilot against a CPU or two pilots sharing a keyboard. Build a fleet, choose the lead ship privately and fight up to five standard skirmishes. The first faction selection screen allows both sides to choose the same faction.

## Play

Open **Star_Skirmishers_1.11.html** in a modern desktop browser. The standalone file includes the game code and art. For a source checkout, run `node build.mjs` from this directory first. The build uses Node's standard library. Node 22 or newer is recommended. No server or account is required.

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

`shell.html` supplies the canvas and touch controls. `build.mjs` inlines the PNG files in `art` and the modules in `src` into one offline HTML file. Unused sprite indices are reserved to keep the 1.1 identifiers stable.

| Module | Responsibility |
| --- | --- |
| catalog, fleet | Four-level equipment definitions, factions, ship stats, draft transactions and fleet purchasing |
| combat, cpu | Fixed 120 Hz simulation, wraparound, forecast, projectiles, replacements and CPU decisions |
| draw, systems | Camera, pixel graphics, warning icons, status panels, effects and sound |
| bay, modes, training, app | Design bay, plans, custom settings, deployments, Academy, controls and match state |

The optional `window.onSkirmishAftermath(seconds)` callback fires once on the first loss. This build leaves the music cue open for the composer.

## Verify

Run these commands from the project directory. Only the last test uses an external dependency. It runs the built HTML with a Canvas implementation and simulated browser input, storage and audio.

```sh
node build.mjs
node tests/rules.mjs
node tests/gravity.mjs
node tests/duels.mjs
node tests/balance.mjs
node tests/restore.mjs
npm install --no-save --package-lock=false @napi-rs/canvas@0.1.100
node tests/flows.cjs
```

The text files under `tests` are recorded simulations. Sides use zero-based indices. For balance runs the specialist is the side opposite pairSide. These small seeded trials are regression checks and starting points for human playtests. Online and four-player games remain future work.

## Online server (in development)

`spacetimedb/` holds a SpacetimeDB 2.19 module for online duels. It runs whole matches with the rules in `src/`: private rooms, faction picks, fleet design, live combat and results. The game's online screens are not built yet, so Online Duel is still unavailable.

```sh
cd spacetimedb
npm install
npm run check
npm test
```
