//! The server of Star Skirmishers. It owns the credits, fleets, combat and results of every online match.
mod debug;
mod fight;
mod flow;
mod tables;
#[cfg(test)]
mod tests;

use flow::*;
use shared::catalog::FACTIONS;
use shared::edits::{design, name_allowed, Edit};
use shared::encode;
use spacetimedb::{reducer, view, AnonymousViewContext, Identity, ReducerContext, SpacetimeType, Table, Timestamp, ViewContext};
use tables::*;

fn sit(ctx: &ReducerContext, room: u64, side: u8, name: &str) -> Result<(), String> {
    let mut name = name.trim().to_uppercase();
    if !name_allowed(&name) {
        return Err("PILOT NAME NOT ALLOWED".into());
    }
    if name.is_empty() {
        name = format!("PILOT {}", side + 1);
    }
    ctx.db.seat().insert(Seat { player: ctx.sender(), room, side, name, faction: None, ready: false, away_until: None });
    Ok(())
}

fn check_entry(ctx: &ReducerContext, version: u32) -> Result<(), String> {
    if version != shared::VERSION {
        return Err("RELOAD THE PAGE OR GET THE LATEST VERSION OF THE GAME".into());
    }
    if ctx.db.seat().player().find(ctx.sender()).is_some() {
        return Err("YOU ARE ALREADY IN A MATCH".into());
    }
    Ok(())
}

#[reducer]
fn create_room(ctx: &ReducerContext, version: u32, name: String) -> Result<(), String> {
    check_entry(ctx, version)?;
    let room = Room { id: 0, code: new_code(ctx), phase: Phase::Lobby, history: Vec::new(), replaying: false, winner: None, ending: None };
    let room = ctx.db.room().insert(room);
    sit(ctx, room.id, 0, &name)
}

#[reducer]
fn join_room(ctx: &ReducerContext, version: u32, name: String, code: String) -> Result<(), String> {
    check_entry(ctx, version)?;
    let room = ctx.db.room().code().find(code.trim().to_uppercase()).ok_or("NO ROOM HAS THIS CODE")?;
    if room.phase != Phase::Lobby {
        return Err("THIS ROOM IS FULL".into());
    }
    sit(ctx, room.id, 1, &name)?;
    enter(ctx, room, Phase::Factions);
    Ok(())
}

#[reducer]
fn leave_match(ctx: &ReducerContext) -> Result<(), String> {
    let (mine, _) = current(ctx, None)?;
    remove_player(ctx, mine, Ending::Left);
    Ok(())
}

#[reducer]
fn pick_faction(ctx: &ReducerContext, faction: u8) -> Result<(), String> {
    let (mine, room) = current(ctx, Some(Phase::Factions))?;
    if usize::from(faction) >= FACTIONS.len() {
        return Err("NO SUCH FACTION".into());
    }
    if mark_ready(ctx, Seat { faction: Some(faction), ..mine }) {
        start_design(ctx, room, false)?;
    }
    Ok(())
}

/// `edits` is a list of `shared::edits::Edit` in its compact form.
#[reducer]
fn submit_fleet(ctx: &ReducerContext, edits: Vec<u8>, lead: u8) -> Result<(), String> {
    let (mine, room) = current(ctx, Some(Phase::Design))?;
    let edits: Vec<Edit> = shared::decode(&edits).ok_or("THESE CHANGES CANNOT BE READ")?;
    if room.replaying && !edits.is_empty() {
        return Err("NO PURCHASES IN A REPLAY".into());
    }
    let row = fleet_row(ctx, ctx.sender())?;
    let draft = design(&read_fleet(&row.base)?, &edits, lead.into())?;
    ctx.db.fleet().player().update(FleetRow { draft: encode(&draft), lead, ..row });
    if mark_ready(ctx, mine) {
        start_fight(ctx, room)?;
    }
    Ok(())
}

#[reducer]
fn unready(ctx: &ReducerContext) -> Result<(), String> {
    let (mine, _) = current(ctx, Some(Phase::Design))?;
    ctx.db.seat().player().update(Seat { ready: false, ..mine });
    Ok(())
}

#[reducer]
fn send_input(ctx: &ReducerContext, first: u32, keys: Vec<u16>) -> Result<(), String> {
    let mine = ctx.db.seat().player().find(ctx.sender()).ok_or("YOU ARE NOT IN A MATCH")?;
    fight::queue_keys(ctx, &mine, first, keys)
}

#[reducer]
fn choose_replacement(ctx: &ReducerContext, slot: u8) -> Result<(), String> {
    fight::pick_replacement(ctx, &current(ctx, Some(Phase::Fight))?.0, slot)
}

#[reducer]
fn next_skirmish(ctx: &ReducerContext) -> Result<(), String> {
    let (mine, room) = current(ctx, Some(Phase::Results))?;
    if mark_ready(ctx, mine) {
        continue_match(ctx, room)?;
    }
    Ok(())
}

#[reducer(client_connected)]
fn on_connect(ctx: &ReducerContext) {
    if let Some(id) = ctx.connection_id() {
        ctx.db.connection().insert(Connection { id, player: ctx.sender() });
        mark_back(ctx, ctx.sender());
    }
}

#[reducer(client_disconnected)]
fn on_disconnect(ctx: &ReducerContext) {
    if let Some(id) = ctx.connection_id() {
        ctx.db.connection().id().delete(id);
    }
    // The same player may have a second window open.
    if !is_connected(ctx, ctx.sender()) {
        mark_away(ctx, ctx.sender());
    }
}

#[reducer]
pub fn away_too_long(ctx: &ReducerContext, timer: AwayTimer) -> Result<(), String> {
    if ctx.sender() != ctx.database_identity() {
        return Err("NOT ALLOWED".into());
    }
    if let Some(s) = ctx.db.seat().player().find(timer.player).filter(|s| s.away_until.is_some()) {
        remove_player(ctx, s, Ending::Disconnected);
    }
    Ok(())
}

#[derive(SpacetimeType)]
pub struct RulesInfo {
    pub version: u32,
}
/// Tells which rules run here.
#[view(accessor = server_info, public)]
fn server_info(_ctx: &AnonymousViewContext) -> Vec<RulesInfo> {
    vec![RulesInfo { version: shared::VERSION }]
}

fn my_seat(ctx: &ViewContext) -> Option<Seat> {
    ctx.db.seat().player().find(ctx.sender())
}

#[view(accessor = my_room, public)]
fn my_room(ctx: &ViewContext) -> Option<Room> {
    ctx.db.room().id().find(my_seat(ctx)?.room)
}

#[derive(SpacetimeType)]
pub struct SeatInfo {
    pub side: u8,
    pub me: bool,
    pub name: String,
    pub faction: Option<u8>,
    pub ready: bool,
    pub away_until: Option<Timestamp>,
}
#[view(accessor = my_seats, public)]
fn my_seats(ctx: &ViewContext) -> Vec<SeatInfo> {
    let Some(mine) = my_seat(ctx) else { return Vec::new() };
    let picking = ctx.db.room().id().find(mine.room).is_some_and(|r| r.phase == Phase::Factions);
    let mut seats: Vec<SeatInfo> = ctx
        .db
        .seat()
        .room()
        .filter(mine.room)
        .map(|s| {
            let me = s.player == mine.player;
            // Picks stay secret until both are in.
            let faction = s.faction.filter(|_| me || !picking);
            SeatInfo { side: s.side, me, name: s.name, faction, ready: s.ready, away_until: s.away_until }
        })
        .collect();
    seats.sort_by_key(|s| s.side);
    seats
}

#[view(accessor = my_fleet, public)]
fn my_fleet(ctx: &ViewContext) -> Option<FleetRow> {
    ctx.db.fleet().player().find(ctx.sender())
}

#[view(accessor = my_snapshot, public)]
fn my_snapshot(ctx: &ViewContext) -> Option<Snapshot> {
    ctx.db.snapshot().player().find(ctx.sender())
}

/// For tests, which call reducers as one player or the other.
#[cfg(test)]
fn seat_of(ctx: &ReducerContext, player: Identity) -> Option<Seat> {
    ctx.db.seat().player().find(player)
}
