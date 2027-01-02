//! Live combat. The clock, the keys of both players, and what each of them gets to see.
use crate::debug::{ensure, note, report, EVENTS, KEYS};
use crate::flow::{abandon, finish_skirmish};
use crate::rate;
use crate::tables::*;
use shared::combat::{Game, Keys, Options};
use shared::sight::{seen_event, SeenEvent, Sight};
use shared::{encode, KEY_COUNT};
use spacetimedb::{reducer, ReducerContext, ScheduleAt, Table, TimeDuration, Timestamp};
use std::cell::RefCell;
use std::collections::HashMap;

pub const STEPS_PER_SECOND: i64 = 120;
const SECOND: i64 = 1_000_000;
/// The same pause as in the local game.
const COUNTDOWN_MICROS: i64 = 2_500_000;
const CHECKPOINT_STEPS: u32 = 120;
/// A fight that falls further behind than this slows down instead of racing to catch up.
const MAX_STEPS_PER_TICK: u32 = 60;
/// Late keys: hold the last ones for 250 ms, then release them.
const HOLD_STEPS: u32 = 30;
const MAX_BATCH: usize = 60;
const MAX_LEAD: u32 = shared::MAX_LEAD + 60;
/// Messages with keys that wait for a full save of the fight, for each player. At most one for each step of a second, and
/// for each step that keys may be ahead.
const MAX_QUEUED: usize = CHECKPOINT_STEPS as usize + MAX_LEAD as usize + 60;

type Position = (u32, Timestamp);

thread_local! {
    /// Fights in progress, kept in module memory because saving on every tick is too slow. This is only a cache:
    /// SpacetimeDB may drop module memory or roll a call back. A game is used only if it stands exactly where the
    /// committed fight row does, and is otherwise rebuilt from the last checkpoint and the keys since.
    static LIVE: RefCell<HashMap<u64, (Position, Game)>> = RefCell::default();
}
fn position(f: &Fight) -> Position {
    (f.step, f.clock_at)
}
fn keep(f: &Fight, game: Game) {
    LIVE.with_borrow_mut(|live| live.insert(f.room, (position(f), game)));
}
fn forget(room: u64) -> Option<(Position, Game)> {
    LIVE.with_borrow_mut(|live| live.remove(&room))
}
/// What a restarted module remembers.
#[cfg(test)]
pub fn forget_fights() {
    LIVE.with_borrow_mut(HashMap::clear);
}

/// Rules every fight must keep, whatever the players do.
fn inspect(ctx: &ReducerContext, f: &Fight, game: &Game) {
    for s in game.ships() {
        let at = || format!("step {} side {}", f.step, s.team);
        let values = [s.x, s.y, s.vx, s.vy, s.angle, s.hp, s.energy];
        ensure(ctx, f.room, values.iter().all(|v| v.is_finite()), "ship values are numbers", || format!("{} {values:?}", at()));
        ensure(ctx, f.room, s.hp <= s.cfg().hp + 0.01, "HP stays below its limit", || format!("{} {} of {}", at(), s.hp, s.cfg().hp));
        ensure(ctx, f.room, (-0.01..=s.cfg().bat + 0.01).contains(&s.energy), "battery stays within its limits", || {
            format!("{} {} of {}", at(), s.energy, s.cfg().bat)
        });
    }
    let finite = game.shots.iter().all(|p| (p.x + p.y + p.vx + p.vy).is_finite());
    ensure(ctx, f.room, finite, "shot values are numbers", || format!("step {}", f.step));
    ensure(ctx, f.room, game.shots.len() < 1000, "shots stay countable", || format!("step {} {} shots", f.step, game.shots.len()));
}

fn queued(ctx: &ReducerContext, room: u64) -> Vec<PilotInput> {
    let mut rows: Vec<PilotInput> = ctx.db.pilot_input().room().filter(room).collect();
    rows.sort_by_key(|r| r.id);
    rows
}

/// The keys that both sides sent for a range of steps. A later message wins over an earlier one.
struct Queue {
    first: u32,
    keys: Vec<[Option<u16>; 2]>,
}
impl Queue {
    fn new(rows: &[PilotInput], first: u32, steps: u32) -> Queue {
        let mut keys = vec![[None; 2]; steps as usize];
        for row in rows {
            for (i, k) in row.keys.iter().enumerate() {
                let at = (row.first as usize + i).checked_sub(first as usize);
                if let Some(slot) = at.and_then(|at| keys.get_mut(at)) {
                    slot[row.side as usize & 1] = Some(*k);
                }
            }
        }
        Queue { first, keys }
    }
}

fn advance(game: &mut Game, step: u32, queue: &Queue, held: &mut [Held]) {
    for (side, h) in held.iter_mut().enumerate() {
        if let Some(keys) = queue.keys[(step - queue.first) as usize][side] {
            *h = Held { keys, missed: 0 };
        } else {
            h.missed += 1;
            if h.missed > HOLD_STEPS {
                h.keys = 0;
            }
        }
    }
    game.step(&[Keys::from(held[0].keys), Keys::from(held[1].keys)]);
}

/// Takes the game out of the cache, so that a call which fails halfway cannot leave a changed one behind.
fn take(ctx: &ReducerContext, f: &Fight) -> Option<Game> {
    if let Some((at, game)) = forget(f.room) {
        if at == position(f) {
            return Some(game);
        }
    }
    let saved = ctx.db.checkpoint().room().find(f.room)?;
    let mut game = Game::load(&saved.game)?;
    let mut held = saved.held;
    let queue = Queue::new(&queued(ctx, f.room), saved.step, f.step.checked_sub(saved.step)?);
    for step in saved.step..f.step {
        advance(&mut game, step, &queue, &mut held);
    }
    game.events.clear();
    Some(game)
}

/// Saves and snapshots are large. The caller knows whether they exist, so that nothing has to read them to find out.
#[derive(Clone, Copy, PartialEq)]
enum Write {
    Insert,
    Update,
}

fn save(ctx: &ReducerContext, f: &Fight, game: &Game, write: Write) {
    let row = Checkpoint { room: f.room, step: f.step, game: game.save(), held: f.held.clone() };
    if write == Write::Insert {
        ctx.db.checkpoint().insert(row);
    } else {
        ctx.db.checkpoint().room().update(row);
    }
}

fn show(ctx: &ReducerContext, f: &Fight, game: &Game, events: [Vec<SeenEvent>; 2], write: Write) {
    let picks = [f.pick0, f.pick1];
    let need: Vec<u8> = game.need.iter().copied().filter(|side| picks[*side as usize].is_none()).collect();
    let mut events = events.map(Some);
    for s in seats_of(ctx, f.room) {
        let side = s.side as usize;
        let sight = Sight::of(game, s.side, need.clone(), Keys::from(f.held[side].keys), events[side].take().unwrap_or_default());
        let row = Snapshot { player: s.player, room: f.room, step: f.step, at: ctx.timestamp, starts_at: f.clock_at, sight: encode(&sight) };
        if write == Write::Insert {
            ctx.db.snapshot().insert(row);
        } else {
            ctx.db.snapshot().player().update(row);
        }
    }
}

/// Starts the clock after the countdown. Keys from before it no longer count.
fn run(ctx: &ReducerContext, f: Fight, game: Game, write: Write) {
    ctx.db.pilot_input().room().delete(f.room);
    let next = Fight {
        clock_at: ctx.timestamp + TimeDuration::from_micros(COUNTDOWN_MICROS), clock_step: f.step, held: vec![Held::default(); 2],
        pick0: None, pick1: None, ..f
    };
    let next = ctx.db.fight().room().update(next);
    let every = ScheduleAt::Interval(TimeDuration::from_micros(SECOND / i64::from(rate::updates(ctx))));
    ctx.db.fight_timer().insert(FightTimer { scheduled_id: 0, scheduled_at: every, room: next.room });
    save(ctx, &next, &game, write);
    show(ctx, &next, &game, Default::default(), write);
    keep(&next, game);
}

pub fn begin_fight(ctx: &ReducerContext, room: u64) -> Result<(), String> {
    let rows = seats_of(ctx, room).iter().map(|s| fleet_row(ctx, s.player)).collect::<Result<Vec<_>, _>>()?;
    let fleets = rows.iter().map(|r| read_fleet(&r.base)).collect::<Result<Vec<_>, _>>()?;
    let lead: Vec<usize> = rows.iter().map(|r| usize::from(r.lead)).collect();
    let game = Game::new(&fleets.iter().collect::<Vec<_>>(), &lead, ctx.random(), Options::default());
    let f = Fight { room, step: 0, clock_at: ctx.timestamp, clock_step: 0, held: vec![Held::default(); 2], pick0: None, pick1: None };
    let f = ctx.db.fight().insert(f);
    run(ctx, f, game, Write::Insert);
    Ok(())
}

pub fn end_fight(ctx: &ReducerContext, room: u64) {
    forget(room);
    ctx.db.fight().room().delete(room);
    ctx.db.checkpoint().room().delete(room);
    ctx.db.fight_timer().room().delete(room);
    ctx.db.pilot_input().room().delete(room);
    ctx.db.snapshot().room().delete(room);
}

#[reducer]
pub fn fight_tick(ctx: &ReducerContext, timer: FightTimer) -> Result<(), String> {
    if ctx.sender() != ctx.database_identity() {
        return Err("NOT ALLOWED".into());
    }
    tick(ctx, timer.room).inspect_err(|e| {
        // The error still has to undo this tick, but the log should say which fight it stopped.
        let f = ctx.db.fight().room().find(timer.room);
        report(ctx, timer.room, "FIGHT ERROR", &format!("step {:?}: {e}", f.map(|f| f.step)));
    })
}

/// Steps that are due by the clock but not played yet.
fn due(ctx: &ReducerContext, f: &Fight) -> i64 {
    let elapsed = ctx.timestamp.to_micros_since_unix_epoch() - f.clock_at.to_micros_since_unix_epoch();
    // The countdown still runs.
    if elapsed < 0 {
        return 0;
    }
    i64::from(f.clock_step) + elapsed * STEPS_PER_SECOND / SECOND - i64::from(f.step)
}

/// Runs the steps that are due.
pub fn tick(ctx: &ReducerContext, room: u64) -> Result<(), String> {
    let Some(f) = ctx.db.fight().room().find(room) else {
        ctx.db.fight_timer().room().delete(room);
        return Ok(());
    };
    // SpacetimeDB skips missed ticks, so the clock decides how many steps to run.
    let behind = due(ctx, &f);
    if behind <= 0 {
        return Ok(());
    }
    let (mut clock_at, mut clock_step) = (f.clock_at, f.clock_step);
    let due = behind.min(i64::from(MAX_STEPS_PER_TICK)) as u32;
    if behind > i64::from(MAX_STEPS_PER_TICK) {
        // Without this, a fight that froze for a moment leaves no trace.
        log::warn!("FIGHT STALLED room {room}: {} ms behind at step {}", behind * 1000 / STEPS_PER_SECOND, f.step);
        clock_at = ctx.timestamp;
        clock_step = f.step + due;
    }

    let rows = queued(ctx, room);
    let queue = Queue::new(&rows, f.step, due);
    let Some(mut game) = take(ctx, &f) else {
        // Only possible if the owner has published other rules during the fight.
        report(ctx, room, "FIGHT CANNOT BE LOADED", "the match ends without a winner");
        abandon(ctx, room);
        return Ok(());
    };
    let losses = game.losses.len();
    let (mut held, mut events, mut step) = (f.held.clone(), [Vec::new(), Vec::new()], f.step);
    while step < f.step + due && !game.done && game.need.is_empty() {
        advance(&mut game, step, &queue, &mut held);
        step += 1;
        // Judge what each player may see at the moment it happens, not at the end of the tick.
        for e in std::mem::take(&mut game.events) {
            for side in 0..2 {
                events[side as usize].extend(seen_event(&game, side, &e));
            }
        }
    }
    if game.done {
        record_kills(ctx, room, &game)?;
        return finish_skirmish(ctx, room, game.winner);
    }

    for (side, (new, old)) in held.iter().zip(&f.held).enumerate() {
        // Keys that arrive a little late are normal. After this many steps the ship lets go of them.
        if old.missed <= HOLD_STEPS && new.missed > HOLD_STEPS {
            let problem = ["KEYS MISSING side 0", "KEYS MISSING side 1"][side];
            report(ctx, room, problem, &format!("none for {} steps at step {step}", new.missed));
        }
        if new.keys != old.keys {
            note(ctx, KEYS, || format!("KEYS room {room} side {side} step {step}: {} to {}", old.keys, new.keys));
        }
    }
    let next = ctx.db.fight().room().update(Fight { step, clock_at, clock_step, held, ..f });
    inspect(ctx, &next, &game);
    let waiting = !game.need.is_empty();
    if waiting {
        ctx.db.fight_timer().room().delete(room);
    }
    for l in &game.losses[losses..] {
        note(ctx, EVENTS, || format!("SHIP DESTROYED room {room} side {} step {step}", l.team));
    }
    if waiting || game.losses.len() > losses || step / CHECKPOINT_STEPS > f.step / CHECKPOINT_STEPS {
        save(ctx, &next, &game, Write::Update);
        for row in rows.iter().filter(|r| r.first + r.keys.len() as u32 <= step) {
            ctx.db.pilot_input().id().delete(row.id);
        }
    }
    show(ctx, &next, &game, events, Write::Update);
    keep(&next, game);
    Ok(())
}

fn record_kills(ctx: &ReducerContext, room: u64, game: &Game) -> Result<(), String> {
    for s in seats_of(ctx, room) {
        let row = fleet_row(ctx, s.player)?;
        let mut f = read_fleet(&row.base)?;
        for (slot, ship) in f.ships.iter_mut().enumerate() {
            if let (Some(ship), Some(p)) = (ship, game.pilot(s.side.into(), slot)) {
                ship.kills = p.build.kills;
            }
        }
        let bytes = encode(&f);
        ctx.db.fleet().player().update(FleetRow { base: bytes.clone(), draft: bytes, ..row });
    }
    Ok(())
}

/// Stores one key mask per step, starting at `first`. If all of them are late, the last one counts from the next step.
pub fn queue_keys(ctx: &ReducerContext, mine: &Seat, first: u32, mut keys: Vec<u16>) -> Result<(), String> {
    // Keys still on their way when a fight ends are normal.
    let Some(f) = ctx.db.fight().room().find(mine.room) else { return Ok(()) };
    if keys.is_empty() || keys.len() > MAX_BATCH || first > f.step + MAX_LEAD {
        return Err("KEYS OUT OF RANGE".into());
    }
    if keys.iter().any(|k| k >> KEY_COUNT != 0) {
        return Err("NO SUCH KEY".into());
    }
    // Nothing moves while a replacement is being chosen.
    if ctx.db.fight_timer().room().find(mine.room).is_none() {
        return Ok(());
    }
    let late = f.step.saturating_sub(first) as usize;
    let missed = late >= keys.len();
    // Steps already played cannot change, but the last key of a late batch still tells what the player holds now, so it
    // counts for the next step. It is queued like any other, so that a rebuilt fight plays it at the same step. Keys from
    // before a countdown no longer count.
    if missed && ctx.timestamp < f.clock_at {
        return Ok(());
    }
    if ctx.db.pilot_input().room().filter(mine.room).filter(|r| r.side == mine.side).count() >= MAX_QUEUED {
        return Err("TOO MANY KEYS WAITING".into());
    }
    if missed {
        let last = first as usize + keys.len() - 1;
        note(ctx, KEYS, || format!("KEYS LATE room {} side {}: for step {last}, used from step {}", mine.room, mine.side, f.step));
    }
    keys.drain(..late.min(keys.len() - 1));
    ctx.db.pilot_input().insert(PilotInput { id: 0, room: mine.room, side: mine.side, first: first.max(f.step), keys });
    // SpacetimeDB's timer cannot keep up with a high rate everywhere: on Windows it comes about 70 times a second at most.
    // The keys of two players arrive more often than that, so they move the fight on as well.
    let updates = rate::updates(ctx);
    if updates > rate::USUAL && due(ctx, &f) >= STEPS_PER_SECOND / i64::from(updates) {
        return tick(ctx, mine.room);
    }
    Ok(())
}

/// The fight goes on once every player who needs a ship has chosen one.
pub fn pick_replacement(ctx: &ReducerContext, mine: &Seat, slot: u8) -> Result<(), String> {
    let f = ctx.db.fight().room().find(mine.room).ok_or("THE FIGHT IS OVER")?;
    let mut game = take(ctx, &f).ok_or("THIS FIGHT CANNOT BE LOADED")?;
    // Checked before anything changes, so the game can go straight back.
    let why = if !game.need.contains(&mine.side) {
        Some("YOU DO NOT NEED A REPLACEMENT")
    } else if !game.reserves(mine.side.into()).any(|s| s.slot == slot) {
        Some("THIS SHIP CANNOT FLY")
    } else {
        None
    };
    if let Some(why) = why {
        keep(&f, game);
        return Err(why.into());
    }
    let next = if mine.side == 0 { Fight { pick0: Some(slot), ..f } } else { Fight { pick1: Some(slot), ..f } };
    let picks = [next.pick0, next.pick1];
    let need = game.need.clone();
    if need.iter().any(|side| picks[*side as usize].is_none()) {
        let next = ctx.db.fight().room().update(next);
        show(ctx, &next, &game, Default::default(), Write::Update);
        keep(&next, game);
        return Ok(());
    }
    for side in need {
        if !picks[side as usize].is_some_and(|slot| game.replace(side, slot.into())) {
            return Err("THIS SHIP CANNOT FLY".into());
        }
    }
    run(ctx, next, game, Write::Update);
    Ok(())
}
