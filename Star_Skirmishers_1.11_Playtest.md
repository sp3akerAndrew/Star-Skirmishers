# Star Skirmishers 1.11 • Playtest log

December 26, 2026

Start with **Local Play → Player vs CPU → Normal**. Choose any faction, buy a hull and press Enter to install Twin Guns. Choose Ready, select a lead ship and begin. Tab shows controls. For a two-player test, pick the same faction on both rows.

## 1. Test the opening economy first

Two cheap Shuttles won **141 of 160** simulated skirmishes against one specialist Interceptor. The specialist won 18 and one ended in mutual destruction. Each side started with 1,000 credits. The two sides flew the same faction. Four seeds, four factions and both starting positions gave 32 trials for each specialist. Both pilots used the Normal CPU.

| Interceptor weapon at III | Shuttle fleet wins | Interceptor wins | Mutual losses |
| --- | ---: | ---: | ---: |
| Missile Launcher | 31 | 1 | 0 |
| Fusion Cannon | 27 | 5 | 0 |
| Targeting Laser | 31 | 1 | 0 |
| Rotating Autocannon | 32 | 0 | 0 |
| Twin Guns | 20 | 11 | 1 |

**Recreate it.** Give the first Shuttle Autocannon I, Twin Guns I and Generator I. Give the second Targeting Laser I and Missile Launcher I. The Interceptor carries one weapon III and Maximum Speed I, leaving 50 credits for later. All ships also carry the free faction level.

Try a human Interceptor with a missile launcher. Swap pilots and try again. Note whether the Interceptor can stay out of range, how much HP the first Shuttle has when it falls, and whether the reserve gets a free finishing shot. The two Shuttles bring 240 base HP against 80. The test changes hull durability, weapon count and reserve access together. It cannot isolate the cause of the advantage. I left the approved costs in place.

## 2. Try a fast planet pass

Use Other Game Modes → Sandbox. Turn on the planet and moon. Set enemies, targets and asteroids to zero for an isolated run. Disable invulnerability to test damage. Fly across the planet's edge, coast, then repeat under thrust.

- Yellow warns of an offscreen planet within 650 units or moon within 350. A crescent represents the moon. Each icon points toward the hazard.
- Orange predicts a collision within 2.5 seconds. Red means one second or less and triggers a short sound. The alert remains visible for an imminent on-screen impact. In local play, read the pilot label.
- The forecast uses current drift, gravity, the moon's orbit and the flyby assist. A sudden turn, sustained thrust, tractor pull or obstacle can invalidate it. In a shared duel a concealed pilot's warning is suppressed to protect their location. Solo keeps your own alert.
- Try the Station. In the controlled pass it entered at 160 world units per second and exited at about 233 coasting, 257 under held thrust and 255 with a timed burn. Its normal powered limit was 81.25. The high entry speed was intentional. Check whether a repeat pass feels earned and whether the warning leaves enough time to turn.
- The localized well keeps a short assist on a clean tangent. No hidden overtime increase remains. The comparison run used the earlier global pull and exit assist with the time multiplier disabled.

Record the hull, speed upgrades, thrust state, alert color, and whether the collision was avoidable. A red warning that appears only after a course correction is different from a late warning while coasting.

## 3. Check fairness and readability

- **Artwork and aim.** Keep the approved grid proportions for this test. Compare the Yahiiri Manta's broad wings and the Shurzix Specter's pod gaps with the other Shuttles. Look at the Canard's port and the three violet Shurzix outlines during turns and at long range. Each class shares a collision polygon. Visible tips and empty cutouts can disagree with that outline. The two known inward-bend misses now register.
- **Faction traits.** The free system has normal mass, costs zero, cannot be sold and advances to II for 200 credits. Ortus pays the surcharge at installation and on subsequent ability upgrades. Astrifer's penalty includes weapon burns and fragments. Yahiiri HP and Shurzix powered speed use the upgraded values. Check the advantage over several rounds, especially on a second cheap hull.
- **Cloak.** Solo shows your ship in gray. In local duels both pilots see the same flicker at I–III and lose the ship at IV. Normal and Hard can estimate from flickers. Check whether the camera, tracking, mines or HUD give away a fully concealed opponent. Physical proximity can still trigger a mine.
- **Shields and reflection.** Sectors spend one hit per discrete impact. Continuous damage spends one hit per ten damage before mitigation. Reflected light shots change sides. A returning round can hurt its previous owner. Ordinary self-fire and same-side damage are disabled.
- **Deployment.** Change a lead or undo a purchase before Begin. Both pilots should see a neutral handoff. Only replacements are available during a skirmish. Try a ten-ship fleet, a 14-character name, Control Disruptor and the Station's third ability. Four ships appear per page. Use the numbered buttons to select another page's ship.
- **Final three seconds.** Fire a missile just before dying. The survivor can still maneuver, take damage and finish a jump. Pausing freezes the timer. A simultaneous wipe with no reserves replays the skirmish without a score or grant. The music callback is ready for the composer's theme. No recording is included.
- **Saved designs.** Review the new price, weapon count and ability slots before applying a 1.1 plan. Old Level V becomes IV. Point Defense moves to abilities and a separate weapon is required. The original plans remain under their old storage key. Browser storage can differ between file locations. Keep the original 1.1 download and profile.

## 4. Verification and remaining checks

The simulation tests covered all 27 upgrade trees, faction traits, sale values, cap checks, cloak levels and CPU difficulties, shield durations, reflection, mine limits, collision samples, jump timing, final-tick damage and two forecast comparisons. Both controlled forecasts were within 0.05 seconds of impact. All 32 mixed CPU duels and 160 opening trials resolved within six simulated minutes each.

The bundled HTML ran through a Canvas test harness with simulated input, local storage and audio. It exercised all eight Academy lessons, both player types, same-faction duels, draft changes, private replacements, old key layouts, a conflicting blueprint, a ten-ship roster and a Sandbox scene with 50 other ships. The tests do not establish live framerate, keyboard rollover, touch behavior, actual sound levels or cross-browser storage behavior. Check these in a desktop browser and on any intended touch device. The test environment had no working local Chrome executable, and the remote browser could not reach the local preview.

The source archive contains the match logs and repeatable tests. Online and four-player play are outside 1.11.
