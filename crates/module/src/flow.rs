//! The course of a match: rooms, phases, results, and players who leave.
use crate::debug::{note, EVENTS};
use crate::fight::{begin_fight, end_fight};
use crate::tables::*;
use shared::encode;
use shared::fleet::{income, standing, Fleet, ROUNDS};
use spacetimedb::rand::Rng;
use spacetimedb::{Identity, ReducerContext, ScheduleAt, Table, TimeDuration};

const AWAY_MICROS: i64 = 30_000_000;
/// No 0, 1, I, L or O, which are easy to misread.
const CODE_LETTERS: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// The caller's seat and room, checked against the phase a reducer allows.
pub fn current(ctx: &ReducerContext, phase: Option<Phase>) -> Result<(Seat, Room), String> {
    let mine = ctx.db.seat().player().find(ctx.sender()).ok_or("YOU ARE NOT IN A MATCH")?;
    let room = ctx.db.room().id().find(mine.room).ok_or("YOU ARE NOT IN A MATCH")?;
    if phase.is_some_and(|p| p != room.phase) {
        return Err("NOT POSSIBLE AT THIS POINT IN THE MATCH".into());
    }
    Ok((mine, room))
}

pub fn new_code(ctx: &ReducerContext) -> String {
    loop {
        let code: String = (0..5).map(|_| char::from(CODE_LETTERS[ctx.rng().gen_range(0..CODE_LETTERS.len())])).collect();
        if ctx.db.room().code().find(&code).is_none() {
            return code;
        }
    }
}

/// Moves the match on and clears both ready marks.
pub fn enter(ctx: &ReducerContext, room: Room, phase: Phase) {
    note(ctx, EVENTS, || format!("PHASE room {} {}: to {phase:?}, results {:?}", room.id, room.code, room.history));
    let room = ctx.db.room().id().update(Room { phase, ..room });
    for s in seats_of(ctx, room.id) {
        ctx.db.seat().player().update(Seat { ready: false, ..s });
    }
}

/// Marks the caller ready. Returns true once both players are.
pub fn mark_ready(ctx: &ReducerContext, mine: Seat) -> bool {
    let mine = ctx.db.seat().player().update(Seat { ready: true, ..mine });
    let seats = seats_of(ctx, mine.room);
    seats.len() == 2 && seats.iter().all(|s| s.ready)
}

/// Opens the design phase. A replay after mutual destruction pays nothing.
pub fn start_design(ctx: &ReducerContext, room: Room, replaying: bool) -> Result<(), String> {
    for s in seats_of(ctx, room.id) {
        let row = ctx.db.fleet().player().find(s.player);
        let mut f = match &row {
            Some(row) => read_fleet(&row.base)?,
            None => Fleet::standard(s.faction.ok_or("CHOOSE A FACTION FIRST")?),
        };
        if !replaying {
            f.cash += income(&room.history, s.side);
        }
        let base = encode(&f);
        let next = FleetRow { player: s.player, draft: base.clone(), base, lead: row.as_ref().map_or(0, |r| r.lead) };
        if row.is_some() {
            ctx.db.fleet().player().update(next);
        } else {
            ctx.db.fleet().insert(next);
        }
    }
    enter(ctx, Room { replaying, ..room }, Phase::Design);
    Ok(())
}

/// Both designs are in. Purchases become permanent and the fight begins.
pub fn start_fight(ctx: &ReducerContext, room: Room) -> Result<(), String> {
    for s in seats_of(ctx, room.id) {
        let row = fleet_row(ctx, s.player)?;
        let mut f = read_fleet(&row.draft)?;
        f.commit();
        let base = encode(&f);
        ctx.db.fleet().player().update(FleetRow { draft: base.clone(), base, ..row });
    }
    let id = room.id;
    enter(ctx, room, Phase::Fight);
    begin_fight(ctx, id)
}

/// Called by live combat when a skirmish is decided. No winner means mutual destruction.
pub fn finish_skirmish(ctx: &ReducerContext, id: u64, winner: Option<u8>) -> Result<(), String> {
    let Some(mut room) = ctx.db.room().id().find(id).filter(|r| r.phase == Phase::Fight) else { return Ok(()) };
    end_fight(ctx, id);
    let Some(winner) = winner else { return start_design(ctx, room, true) };
    room.history.push(winner);
    enter(ctx, room, Phase::Results);
    Ok(())
}

/// Both players chose to go on from the results screen.
pub fn continue_match(ctx: &ReducerContext, room: Room) -> Result<(), String> {
    if !standing(&room.history, ROUNDS).complete {
        return start_design(ctx, room, false);
    }
    // A rematch starts from the faction screen with new fleets.
    for s in seats_of(ctx, room.id) {
        ctx.db.fleet().player().delete(s.player);
        ctx.db.seat().player().update(Seat { faction: None, ..s });
    }
    enter(ctx, Room { history: Vec::new(), ..room }, Phase::Factions);
    Ok(())
}

/// Ends a match that cannot go on, without a winner.
pub fn abandon(ctx: &ReducerContext, id: u64) {
    end_fight(ctx, id);
    if let Some(room) = ctx.db.room().id().find(id) {
        enter(ctx, Room { winner: None, ending: Some(Ending::Disconnected), ..room }, Phase::Over);
    }
}

/// Removes a player. If a match was under way, the player who stays is told how it ended.
pub fn remove_player(ctx: &ReducerContext, mine: Seat, ending: Ending) {
    note(ctx, EVENTS, || format!("PLAYER GONE room {} side {}: {ending:?}", mine.room, mine.side));
    ctx.db.seat().player().delete(mine.player);
    ctx.db.fleet().player().delete(mine.player);
    ctx.db.away_timer().player().delete(mine.player);
    end_fight(ctx, mine.room);
    let Some(room) = ctx.db.room().id().find(mine.room) else { return };
    let left = seats_of(ctx, room.id);
    if left.is_empty() {
        ctx.db.room().id().delete(room.id);
        return;
    }
    if room.phase == Phase::Over {
        return;
    }
    // A match that already has a winner keeps that result, also while the skirmishes after it are played.
    let decided = standing(&room.history, ROUNDS).winner;
    // If the other player is away as well, the connection problem may not be theirs, so nobody wins.
    let nobody = ending == Ending::Disconnected && left.iter().all(|s| s.away_until.is_some());
    let (winner, ending) = match decided {
        Some(winner) => (Some(winner), Ending::Finished),
        None => ((!nobody).then_some(1 - mine.side), ending),
    };
    enter(ctx, Room { winner, ending: Some(ending), ..room }, Phase::Over);
}

pub fn is_connected(ctx: &ReducerContext, player: Identity) -> bool {
    ctx.db.connection().player().filter(player).next().is_some()
}

pub fn mark_away(ctx: &ReducerContext, player: Identity) {
    let Some(s) = ctx.db.seat().player().find(player).filter(|s| s.away_until.is_none()) else { return };
    let until = ctx.timestamp + TimeDuration::from_micros(AWAY_MICROS);
    note(ctx, EVENTS, || format!("PLAYER AWAY room {} side {}", s.room, s.side));
    ctx.db.seat().player().update(Seat { away_until: Some(until), ..s });
    ctx.db.away_timer().insert(AwayTimer { scheduled_id: 0, scheduled_at: ScheduleAt::Time(until), player });
}

pub fn mark_back(ctx: &ReducerContext, player: Identity) {
    ctx.db.away_timer().player().delete(player);
    let Some(s) = ctx.db.seat().player().find(player).filter(|s| s.away_until.is_some()) else { return };
    note(ctx, EVENTS, || format!("PLAYER BACK room {} side {}", s.room, s.side));
    ctx.db.seat().player().update(Seat { away_until: None, ..s });
}
