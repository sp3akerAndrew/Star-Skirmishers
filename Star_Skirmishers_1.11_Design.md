# Star Skirmishers 1.11
## Fleet, combat and upgrade design

**1.11 playtest specification • December 26, 2026**  
The 1.1 build remains unchanged. This sheet supersedes the earlier proposals for variable tree lengths, fleet sizes, hull names and self-damage. The four-level structure and hull order are settled. The individual level effects and tuning figures below are first-pass recommendations.

## 1 • What a pilot can buy

Every weapon, ability and system has four purchasable levels. Level I installs the equipment. A higher level replaces its earlier value or adds the stated benefit. Stock hull characteristics are available without purchases. Each weapon or ability takes one slot regardless of level. No duplicate installs.

| Purchase | Standard price | Invested at standard prices | Refund for selling just this committed level |
| --- | ---: | ---: | ---: |
| I | 100 | 100 | 50 |
| II | 200 | 300 | 100 |
| III | 300 | 600 | 150 |
| IV | 400 | 1,000 | 200 |

Use a **250-credit hull**, a **2,000-credit limit including the hull**, six ships in Standard and up to ten in Custom Skirmish. Keep Sandbox free. Preserve the 1,000 starting grant and the five-skirmish match. A win earns a 10% bonus for the opening victory, 20% for a comeback and 5% for a repeat win. Unspent credits stay with the fleet.

The examples below use standard prices unless stated otherwise.

- A fresh, armed ship costs at least 350. The opening grant buys at most two. A pilot can buy two hulls and five Level I installs for exactly 1,000.
- One opening specialist can take a Level III weapon and one Level I support item for 950. A Level IV weapon requires a later grant.
- A mature specialist can take one IV, one III and one I for 1,950 including the hull. A flexible rival can take two IIIs, one II and two Is for the same price. Two IVs would cost 2,250.
- At standard prices, the largest attainable total is 1,950. Ortus can reach 2,000 with a Station (250), two Level III weapons (1,200) and three abilities at levels II, I and I (330 + 110 + 110). For a 1,950-credit build, show “1,950 / 2,000 CR · 50 CR remaining” and explain when no upgrade fits. That last 50 stays available to the fleet. At 1,850 a 200-credit purchase exceeds the cap by 50, even if fleet cash is plentiful.
- Undo unconfirmed purchases at full value. Return half the original price of each committed level sold, starting at the top. A committed hull returns 125. Keep changes provisional until Begin Skirmish. Cancelling a draft restores the original equipment and money together.

**First balance question.** Can two generalists with many Level I installs routinely beat one skilled specialist? Compare equal-credit fleets on both sides of the same starting positions. Record unanswered damage, remaining HP, time to kill and surviving reserves. Watch cheap automatic weapons in particular.

## 2 • The new hull order

| Type and name | Prior hull | Base → max HP | Base → max battery | Weapon / ability slots | Shield sectors | Speed / acceleration / turn | Base mass |
| --- | --- | --- | --- | --- | --- | --- | ---: |
| I · Interceptor | Interceptor | 80 → 160 | 80 → 160 | 2 / 2 | 2 sides | 90 / 100 / 40 | 1.0 |
| II · Shuttle | Vanguard | 120 → 200 | 100 → 180 | 3 / 2 | 2 forward, 1 rear | 70 / 75 / 70 | 1.5 |
| III · Station | Bastion | 160 → 240 | 120 → 200 | 4 / 3 | 4 quadrants | 25 / 30 / 100 | 2.2 |

The Station keeps the extra ability slot. Display the new order consistently in the bay, lessons, fleet cards and announcements. Preserve the original maneuvering profiles and collision outlines for the first test.

### Faction selection · confirmed

- Each pilot independently chooses Astrifer, Ortus, Yahiiri or Shurzix for their fleet. Opposing pilots may choose the same faction.
- Default the CPU to **Random** and allow the player to select a specific opponent faction. For Random, draw once per match from all four factions, including the player’s faction. Keep that choice across skirmishes.
- Track pilot identity separately from faction. Use distinct player colors and P1, P2 or CPU labels to distinguish identical ships in combat, on hazard warnings and in results. Hide enemy indicators whenever cloaking conceals the ship.

### Faction traits · provisional

Every Interceptor, Shuttle and Station starts with its faction’s free upgrade and carries its drawback. These traits are subject to change after playtesting. The hull and equipment tables show values before faction modifiers.

| Faction | Free starting upgrade | Drawback |
| --- | --- | --- |
| **Astrifer** | Sector Shields I · 3 hits per sector | All weapon damage −5% |
| **Ortus** | Hull Armor I · +20 HP | Ability upgrades cost 10% more |
| **Yahiiri** | Acceleration I · +15% acceleration | Maximum HP −5% |
| **Shurzix** | Battery I · +20 energy | Maximum speed −5% |

**Working assumptions for the first playtest**

- The free level costs 0 credits, takes no space under the spending cap and cannot be sold. It counts toward the normal Level IV maximum and uses the usual equipment mass. The next purchase is Level II at 200 credits.
- Apply each 5% reduction once to the upgraded value. Astrifer’s penalty covers every damage component of a weapon, including fragments and burns. Ability and collision damage are unchanged. Yahiiri ships start at their reduced maximum HP. The Shurzix penalty affects powered top speed only.
- Charge Ortus 110, 220, 330 and 440 credits for ability levels I through IV, including the initial install. A fully upgraded ability costs 1,100 credits. Refund half the price actually paid for each committed level sold. Weapons and systems retain standard prices.

### Hull artwork

**Astrifer Interceptor · E · Canard.** Keep the narrow white body, blue side boosters, flat blue nose cap and two swept forward fins. Add a single tiny oval vision port on the centerline where the forward fins meet the white fuselage. Leave white metal between the port and the nose cap. Preserve the existing collision footprint.

**Yahiiri · third faction.** The green alien fleet uses lime and gold, overlapping dragon-scale armor and smooth forked horns. Earlier concept sheets labeled “Shurzix” show the Yahiiri designs. Keep the tapered gold cockpit on the two smaller hulls.

- **Type I Interceptor · Lancer.** Use variant B with smooth horns and no branching antlers.
- **Type II Shuttle · Manta.** Use variant B with sweeping wings, curved rear cutouts and widely spaced twin engines.
- **Type III Station · Lotus.** Use the approved combination of Hive’s seven small hexagonal gold windows in rows of 2–3–2 and Crest’s full armored spine. Keep the four curved, gold-tipped wings, deep side cutouts and two closely paired engines at the center of the stern.

**Shurzix · fourth and final faction.** Use palette A · Coal. Keep the armor coal black with graphite highlights. Trace the hull and its cutouts in bright electric violet so pilots can see the silhouette against dark space. Check that the outline holds up at maximum zoom-out and during turns.

**Type I Interceptor · Wraith.** Use variant C. Preserve the long pointed nose, small amethyst cockpit and swept blades that extend past the twin engines. Trace the narrow gaps between the blades and the fuselage in violet.

**Type II Shuttle · Specter.** Use variant C. Two short horizontal spars join the central diamond hull to pointed outboard pods. Keep the central bow slightly ahead of the pods, with a small amethyst cockpit on the centerline and one engine at the rear of each pod. Preserve the open gaps on both sides of each spar.

**Type III Station · Titan.** Use variant G of Citadel. Keep four broad obsidian diamonds pointing toward the four corners, a recessed diamond bridge with three amethyst windows, the violet perimeter and two adjacent stern engines.

### Hull size audit · December 25

**Playtest decision.** Keep the sizes shown in Star_Skirmishers_Hull_Grid.png for now. During playtesting, revisit any hull that looks noticeably larger or smaller than the average of the other three ships in its class. Start with the Yahiiri Manta, whose swept wings make it look larger than the other shuttles. Check whether the difference affects aiming or how often shots connect before resizing it.

Compare factions within each class. The 1.1 renderer uses the same frame and collision polygon for both factions in a class. The seven new designs below are projections into those same frames. These estimates predate the playable build. The 1.11 sprites use the approved grid sizes. Keep the fitting trials below as future experiments.

| Class and battle frame | Astrifer | Ortus | Yahiiri | Shurzix | Suggested area |
| --- | ---: | ---: | ---: | ---: | ---: |
| Interceptor · 22 × 58 | Canard ≈867 | 697 | Lancer ≈552 | Wraith ≈543 | 700 |
| Shuttle · 64 × 38 | 1,154 | 1,021 | Manta ≈1,058 | Specter ≈1,236 | 1,090 |
| Station · 50 × 50 | 1,737 | 1,768 | Lotus ≈1,302 | Titan ≈1,938 | 1,750 |

Areas are in square battle pixels, facing up at 1×. Count cockpit, hull outline and engine housings. Omit open space, exhaust, equipment and effects. The five 1.1 sprites use nearest-neighbor sampling in Canvas. Estimates use the fraction of the tight concept bounds occupied by the silhouette, scaled to the full class frame. Edge pixels contribute proportionally. Canard replaces the old Astrifer Interceptor in this comparison. The area targets are proposals. The Shuttle target retains the existing midpoint goal, including the 2% aim for Manta.

**Proportions.** Filling each frame changes width relative to height. Positive numbers indicate a wider silhouette and negative numbers a narrower one. These are differences from the source artwork, before any hand fitting.

| Class | Astrifer | Ortus | Yahiiri | Shurzix |
| --- | ---: | ---: | ---: | ---: |
| Interceptor | +34% | +12% | +11% | +18% |
| Shuttle | −5% | +3% | +12% | +26% |
| Station | +4% | −2% | +5% | −4% |

**Suggested fitting trials.** Keep the shared frame and centerline. Check the final opaque count after pixel rounding.

- Interceptors. Try Canard at 18 × 58 inside its frame (≈709). Widen the central bodies of Lancer and Wraith by about 150 pixels of area each, keeping the horns and sweeping blades distinct.
- Shuttles. Manta needs roughly 16 more pixels at each inner wing root to reach 1,090. Try Specter at 56 × 38 (≈1,081) and move its pod tips aft to follow the sloping hitbox. Preserve the air gaps between the pods and the center hull.
- Stations. Try Titan at 48 × 48 (≈1,786) with the four tips pulled slightly inward. Lotus needs about 450 additional solid pixels to approach 1,750. Test broader wing roots and a thicker spine while retaining the four curved cutouts and seven windows.

**Collision check.** See Star_Skirmishers_Hull_Audit.png. The 1.1 point-in-polygon test assumes convex hulls, but the Interceptor and Shuttle outlines contain inward bends. With a radius-2 shot centered on each battle pixel, 72 Interceptor and 112 Shuttle positions inside the specified polygons failed the collision test. The Station had none. Check local coordinates (−2.5, −18.5) on the Interceptor and (−15.5, −0.5) on the Shuttle. Both should register a hit. The 1.11 build uses a concave-compatible containment check and retains the edge-distance test. Both sample impacts now pass. Even with containment corrected, roughly 25% of Specter’s projected area and 17% of Manta’s would remain beyond that shot’s reach. Recheck all final hulls upright, at 45° and at maximum zoom-out.

The Ortus Shuttle gets three exhaust trails and the Astrifer Shuttle keeps two. At Maximum Speed IV every Interceptor nozzle lights during thrust. Distinguish coasting from powered movement even when a gravity pass has driven speed above the engine limit.

## 3 • Weapons in bay order

Keep the list stable between purchases. Place comparable weapons next to each other, and show range, energy per shot or per second, reload and mass in the same positions on every detail card. For automatic weapons, show tracking limits. For scatter and fragments, distinguish per-projectile damage from a theoretical full hit. Distances are game units measured from the muzzle.

### Guns and lasers

| Weapon | I · 100 | II · 200 | III · 300 | IV · 400 |
| --- | --- | --- | --- | --- |
| Twin Guns | Two rounds, 2.75 damage each, 540 reach | Round speed 570 → 700 | Energy per pair 6 → 5 | Cycle time 0.108 → 0.078 s |
| Rotating Autocannon | Independent tracking, 330 reach | Turret traverse 2.35 → 3.7 rad/s | Reach 465 | Cycle time 0.26 → 0.19 s |
| Targeting Laser | Automatic close lock, 180 reach, 22 damage/s | Reach 210 | Reach 252 | 33 damage/s |
| Beam Laser | Manually aimed forward beam, 400 reach, 38 damage/s | Reach 540 | 54 damage/s | Sustained contact ramps damage up to 60% higher, resetting on lost contact |

The manual beam gets its range early because the pilot has to hold a narrow line on a moving target. The automatic laser must close to fight. Keep its energy drain at 30/s and the manual beam at 40/s for the first test. The automatic laser cannot lock a concealed target. A manually aimed beam can still hit one.

### Heavy direct fire

| Weapon | I · 100 | II · 200 | III · 300 | IV · 400 |
| --- | --- | --- | --- | --- |
| Fusion Cannon | 30 damage, 360 reach, 32 energy | Bolt speed 410 → 533 | Reach 440 | 37.5 damage and 20% larger bolt |
| Charge Cannon | Hold up to 2 s for 48 damage, release to fire | Full charge in 1.4 s | 63 maximum damage and faster bolt | Oversized full charge, 80 maximum damage and one extra hit of projectile durability |

Keep the Charge Cannon's visible color change at full charge on every level. Its long windup earns an earlier handling improvement. The Fusion Cannon remains immediately available.

### Guided and long-range fire

| Weapon | I · 100 | II · 200 | III · 300 | IV · 400 |
| --- | --- | --- | --- | --- |
| Missile Launcher | Straight shot, 400 reach, 18 damage, 25 energy | Straight shot, 600 reach | 800 reach and light guidance | 1,040 reach, strong guidance and speed 335 → 430 |
| Rear Torpedo | Aft shot, 350 reach, light tracking, 9 damage | Reach 430 | Reach 510 and stronger tracking | 14 damage and reload 0.42 → 0.32 s |
| Homing Plasma | Slow seeker, 27 damage, 6 s life | Modest steering improvement, 1.4 → 1.7 rad/s | 8 s life and speed 150 → 190 | 38 damage, tighter steering at 2.3 rad/s and durability 5 → 6 |
| Frag Cannon | Tap to launch, tap again to burst into eight 7-damage shards | Shards travel 220 instead of 180 | Twelve shards, 280 travel and higher shard speed | Four of the twelve split once into three short-lived secondary fragments each |

Plasma retains its three-orb limit per firing ship and half damage in the last five seconds. With a six-second life, only the first second does full damage. At eight seconds the full-damage window triples. That makes Level III a substantial offensive upgrade. Test whether 36 energy per shot is justified at Level I. Increase visual size at launch, shrink and dim with age, and keep the existing collision radius for this trial.

The Frag Cannon keeps manual timing. Removing self-damage already improves a close burst. Start with seven damage per primary shard at every level and five per secondary fragment. Do not stack the previous shard damage increase on top of the larger pattern.

### Area denial and close combat

| Weapon | I · 100 | II · 200 | III · 300 | IV · 400 |
| --- | --- | --- | --- | --- |
| Proximity Mines | Seven stationary mines, 24 damage | Wider blast and 32 damage | Ten mines and durability 2 → 3 | Short-range pursuit inside a strict 250-unit leash |
| Scatter Battery | Six pellets, 286 reach | Reach 420 | Nine pellets | Twelve pellets and reload 0.50 → 0.40 s |
| Flamethrower | Continuous narrow flame, 110 reach | Reach 154 | Wider cone and damage 54 → 73/s | Two seconds of residual burn after breaking contact |
| Battering Ram | 72 reach, 24 damage plus closing-speed bonus | Reach 108 | 34 damage and 75% incoming damage reduction for 0.5 s on activation | Pierce sector shields and increase the closing-speed bonus |

Mines share a fleet pool. Show free spaces live. Laying at the limit detonates the oldest first. When a replacement has a lower limit, keep existing mines and block drops until the count returns to the limit. Acquire within 210 units, stop steering on loss of detection or cloak, and never travel beyond 250 units from the drop point. A proximity fuse can still trigger on physical proximity.

The ram gets its safety window at III to make a committed approach viable before full investment. The IV ram can bypass a sector, while the active Energy Shield still counters it.

## 4 • Abilities

The table lists standard prices. Ortus pays 10% more at each level.

| Ability | I · 100 | II · 200 | III · 300 | IV · 400 |
| --- | --- | --- | --- | --- |
| Point Defense | Manual pulse, 14 energy, 120 radius | Radius 162 | Cost 12 energy | Double zap against resistant projectiles |
| Energy Shield | Hold for up to 2 s on stock battery | Lower startup cost, up to 2.5 s | Lower drain, up to 3.5 s | Reflect light rounds, same 3.5 s limit |
| Energy Ring | One thick wave, 175 radius, speed 200 | Radius 255 | Damage 16 → 23, retain slower speed | Second pulse after a short delay |
| Tractor Beam | 1,500 reach, pull strength 210 | Strength 315 | Reach 1,750 | Strength 410 and drain 20 → 16/s |
| Control Disruptor | 650 reach, 15 energy, four seconds of forced rotation | Speed 370 → 510 | Reach 850 | Cost 12 energy and speed 600 |
| Cloaking | Partial concealment for up to 5 s | Partial concealment for up to 9 s | Partial concealment while powered | Complete concealment while powered |

- **Point Defense** takes out a standard launcher missile or a small or medium asteroid in one pulse. Retain close ship damage, resistant projectiles and unblockable beams. Treat offensive use as a cloak reveal. Count it only as an ability when checking slots. Require a separate weapon to deploy.
- **Energy Shield** scales startup and drain to the hull's unmodified capacity. Pause regeneration during use. At I, spend 20% at startup and 40% per second. At II, spend 10% and 36% per second. At III and IV, spend 10% and 90% divided by 3.5 per second. An upgraded battery extends duration. Block rocks and halve planet damage at every level.
- **Energy Ring** hits each target at most once per wave. Visually align the broad plasma front with the damaging edge. **Tractor Beam** respects mass, opposing thrust and a target's visibility. A pull needs to leave enough battery for a follow-up attack.
- **Control Disruptor** leaves weapons and thrust available at every level. Ignore additional disruption during the four-second effect and for five seconds after it ends. No gun silence. Use a cyan electrical projectile and remove the floating SPIN caption.
- **Cloaking** retains the 20% powered movement penalty, energy draw and firing reveal. In solo, show the owner a gray silhouette and private hazard warnings. The shared display shows flicker at I–III and hides the ship at IV. Suppress public markers, tracking, mine steering and camera cues during concealment. A hit briefly reveals the target. Normal and Hard may estimate from visible flickers at I–III. Test IV with no fresh position information between reveals.

## 5 • Systems and mass

All percentages below are totals relative to stock. Apply the listed value once.

| System | I · 100 | II · 200 | III · 300 | IV · 400 |
| --- | --- | --- | --- | --- |
| Maximum Speed | +10% | +20% | +30% | +40% |
| Acceleration | +15% | +30% | +45% | +60% |
| Turning | +10% | +20% | +30% | +40% |
| Hull Armor | +20 HP | +40 HP | +60 HP | +80 HP |
| Battery | +20 energy | +40 energy | +60 energy | +80 energy |
| Generator | 13 energy/s | 16 energy/s | 18 energy/s | 20 energy/s |
| Sector Shields | 3 hits per sector | 4 hits | 5 hits | 6 hits |

A sector absorbs half the damage from a weapon hit, blocks asteroid damage and protects only its own arc. Damage the sector covering the impact. Keep the flicker and blue hit flash. Spent sectors stay down for the skirmish.

**Proposed mass trial.** Use percentages of bare hull mass, added together. Replace overlapping penalties from the old equipment table. Extra armor still matters even when it brings an Interceptor up to a stock Station's HP.

| Equipment | Mass at I | Each further level |
| --- | ---: | ---: |
| Speed, acceleration, turning | 0% | 0% |
| Armor | 5% | 5% |
| Battery, Generator, Sector Shields | 2% | 1% |
| Targeting Laser, Twin Guns, Flamethrower, Rear Torpedo | 0% | 0% |
| Beam Laser, Missile Launcher, Frag Cannon, Scatter Battery, Rotating Autocannon, Proximity Mines | 5% | 1% |
| Fusion Cannon, Charge Cannon, Homing Plasma, Battering Ram | 9% | 1% |
| Point Defense, Control Disruptor | 8% | 1% |
| Cloaking, Energy Ring | 10% | 1% |
| Tractor Beam, Energy Shield | 12% | 1% |

For each 10% added mass, try reducing powered speed by 3%, acceleration by 5% and turning by 2% relative to the upgraded unloaded values. Apply each sum once. Use the actual mass for impacts and tractor resistance. Before faction traits, an Interceptor with Armor IV and Cloaking I carries 30% extra mass. Before activating cloak it has 160 HP, 81.9 speed, 85 acceleration and 37.6 turn rate. A pilot can see the cost of matching a Station's HP before committing.

Show current → projected values for all four movement statistics including mass. Show the active-cloak penalty separately. Keep gravity-acquired momentum when a ship leaves the well.

## 6 • From design to deployment

- Up and Down browse items. Left and Right switch tabs. Enter buys and Minus sells. Ignore shortcuts while naming or confirming a dialog. Keep mouse input and controls help available. Preserve each weapon's assigned key when sorting the catalog.
- Propose C and Numpad 3 for the Station's third ability. Preserve remaps, reserve jump separately, and recalculate Sandbox spare keys after binding. Include the slot in touch, controls help and AI decisions.
- Each pilot privately chooses a lead ship. Hide the fleet on handoff. After the second choice, show **Begin Skirmish** and **Go Back to Ship Design** on a neutral screen. Back opens only the returning pilot's draft after a privacy prompt. Reconfirm a changed lead. Only Begin commits both drafts and starts the countdown.
- Midbattle replacement offers **Resume Battle** and **Change Selection**. Preserve the opponent's privacy and prevent shopping. Show upgrades under each ship with a fixed level column. Test Control Disruptor and long custom names in six- and ten-ship layouts.
- On the right, show small HP pixels above vertical battery cells at a consistent scale. Local humans see both sets. Solo shows the human's own values only. Keep mine capacity on the owner's panel. Include the faction in every destruction notice, for example “ORTUS SHUTTLE LOST”.
- Use wrap-aware edge warnings for the planet and moon. The minimap proposal has been retired. Show a yellow icon for an offscreen planet within 650 units or moon within 350 units. Orange predicts impact within 2.5 seconds. Red indicates one second or less and triggers a short chirp when danger begins. Keep urgent warnings while the hazard is visible. Follow current drift, gravity, orbital motion and any active assist. New thrust, pulls and other collisions can change the forecast. Label each affected local pilot. All four factions are in scope for 1.11. Keep online and four-player modes for later.

## 7 • The three seconds after destruction

Start one **3.00-second simulation timer** on the first destruction. Remove the dead ship from collision and targeting, emit one explosion and record the loss once. Keep the survivor under full control. Advance shots, mines, burning, energy, gravity, obstacles and any legitimate jump already underway. Dead pilots cannot issue fresh commands. Pause freezes the timer. A second death never resets it. Leave a cue for the composer's short theme, with the actual result withheld until resolution.

| State at expiry | Next action |
| --- | --- |
| One ship destroyed, that fleet has reserves | Select one replacement. Keep the survivor's state. |
| Both destroyed, both fleets have reserves | Collect both private selections in one deployment break. |
| Exactly one fleet has no ships left | Award the skirmish to the fleet with a survivor or reserves. |
| Neither fleet has any ships left | Mutual destruction. Replay with repaired fleets, no score and no new grant. |

Resolve impacts on the last tick before checking reserves. Queue completed jumps separately from deaths. A jump alone never starts the aftermath or awards a kill. Avoid a second delay on the results screen. If a late hit is lethal at 2.9 seconds, resolve both losses at 3.0 seconds. A shot still flying at 3.1 seconds cannot reverse a settled skirmish. In a continuing skirmish, preserve hazards across the deployment pause.

**Friendly fire is off.** Ignore all same-side damage and harmful effects, including plasma, blasts, shards, burns, mines and control effects. Apply this to Sandbox too. Keep environmental impacts dangerous. Proposed reflection rule follows 1.1 ownership transfer. A deflected round belongs to the defending side and can hit its former owner as an enemy shot. Apply the same rule to any fragments it creates.

## 8 • Checks before the next playtest

1. **Saved plans.** Map old Bastion to Station and old Vanguard to Shuttle by identity. Preview the migration of Level V to IV, Point Defense from weapon to ability, new slot conflicts and revised cost before applying a plan. Retain an untouched original. Flag ships left without a weapon.
2. **AI.** Replace fixed five-slot loops in fleet buying. Test shopping in slots six and ten. Learn from observed losses to outranging Interceptors. Try guided fire, frag screening or an intercept build. Compare wraparound routes, predicted crossings, a planetary pass and waiting. A Station should conserve energy, turn healthy sectors into fire and pull a committed target into range.
3. **Gravity.** Remove the hidden time multiplier. Compare a localized well with the old exit assist under matching Sandbox and duel conditions. Test coasting, held thrust and a timed burn with all three hulls. Watch whether a Station can gain and retain useful momentum.
4. **Combat art and audio.** Rebuild the Autocannon as a braced turret and Generator as a wound coil. Slim both missile bodies and extend exhaust. Shrink gun rounds and give them a mechanical report. Use a turbulent flame cone, a steel piston ram and a distinct electronic plasma sound. Paint gray mines with red lights and blue Astrifer or orange Ortus trim. Preserve the faint blue spiral, smooth the red galaxy with fine pixels and remove the large background cross.
5. **Edge cases.** Check all four cloak levels against each difficulty. Test a self-crossing missile, plasma and frag volley, a reflected enemy round, full-capacity mine swaps, simultaneous deaths and a late kill during a jump. Verify exactly one score change, explosion and kill credit per applicable event.
6. **Release presentation.** Use Star Skirmishers throughout. Test the new order in deployment art, lessons, blueprints and results. Verify that an old saved control scheme still leaves both players a safe jump key.

Check the Canard sprite at native resolution and maximum zoom-out, including a 45° heading. Keep the port small enough to read as a porthole.
