//! All tables are private. Players read only through the views in lib.rs.
//! Fleets, saves and snapshots are the shared types in their compact form. Client and server always have the same ones,
//! because the server refuses players who have other rules.
use crate::fight::fight_tick;
use crate::away_too_long;
use crate::reports::{forget_log, forget_sender, ReportKind};
use shared::fleet::Fleet;
use spacetimedb::{table, ConnectionId, Identity, ReducerContext, ScheduleAt, SpacetimeType, Timestamp};

#[derive(SpacetimeType, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Lobby,
    Factions,
    Design,
    Fight,
    Results,
    Over,
}
#[derive(SpacetimeType, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Finished,
    Left,
    Disconnected,
}

#[table(accessor = room)]
#[derive(Clone, Debug)]
pub struct Room {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    #[unique]
    pub code: String,
    pub phase: Phase,
    /// The winning side of each skirmish, or `shared::fleet::TIE`, which gives no point.
    pub history: Vec<u8>,
    /// No longer used. A column can only be removed together with all matches.
    pub replaying: bool,
    /// Set once the phase is over. The winner stays empty if both players lost their connection.
    pub winner: Option<u8>,
    pub ending: Option<Ending>,
}

#[table(accessor = seat)]
#[derive(Clone, Debug)]
pub struct Seat {
    #[primary_key]
    pub player: Identity,
    #[index(btree)]
    pub room: u64,
    pub side: u8,
    pub name: String,
    pub faction: Option<u8>,
    pub ready: bool,
    /// When a disconnected player forfeits.
    pub away_until: Option<Timestamp>,
}

#[table(accessor = fleet)]
#[derive(Clone, Debug)]
pub struct FleetRow {
    #[primary_key]
    pub player: Identity,
    /// The fleet at the start of the design phase, and the one that was sent since.
    pub base: Vec<u8>,
    pub draft: Vec<u8>,
    pub lead: u8,
}

#[table(accessor = connection)]
pub struct Connection {
    #[primary_key]
    pub id: ConnectionId,
    #[index(btree)]
    pub player: Identity,
}

#[table(accessor = away_timer, scheduled(away_too_long))]
pub struct AwayTimer {
    #[primary_key]
    #[auto_inc]
    pub scheduled_id: u64,
    pub scheduled_at: ScheduleAt,
    #[unique]
    pub player: Identity,
}

#[table(accessor = fight)]
#[derive(Clone, Debug)]
pub struct Fight {
    #[primary_key]
    pub room: u64,
    /// Steps of 1/120 second played so far. Step `clock_step` is due at `clock_at`.
    pub step: u32,
    pub clock_at: Timestamp,
    pub clock_step: u32,
    /// Keys held on each side, and for how many steps newer ones have been missing.
    pub held: Vec<Held>,
    /// Replacement ships chosen while the other player is still choosing.
    pub pick0: Option<u8>,
    pub pick1: Option<u8>,
}
#[derive(SpacetimeType, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub keys: u16,
    pub missed: u32,
}

/// A full save of the fight, written once per second.
#[table(accessor = checkpoint)]
pub struct Checkpoint {
    #[primary_key]
    pub room: u64,
    pub step: u32,
    pub game: Vec<u8>,
    pub held: Vec<Held>,
}

/// Keys since the last full save, one mask per step starting at `first`.
#[table(accessor = pilot_input)]
pub struct PilotInput {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    #[index(btree)]
    pub room: u64,
    pub side: u8,
    pub first: u32,
    pub keys: Vec<u16>,
}

#[table(accessor = snapshot)]
pub struct Snapshot {
    #[primary_key]
    pub player: Identity,
    #[index(btree)]
    pub room: u64,
    pub step: u32,
    pub at: Timestamp,
    /// The countdown ends then, at the start of a fight and after each replacement.
    pub starts_at: Timestamp,
    /// What this player may know, a `shared::sight::Sight`.
    pub sight: Vec<u8>,
}

#[table(accessor = fight_timer, scheduled(fight_tick))]
pub struct FightTimer {
    #[primary_key]
    #[auto_inc]
    pub scheduled_id: u64,
    pub scheduled_at: ScheduleAt,
    #[unique]
    pub room: u64,
}

/// One row at most, with id 0. The levels are in debug.rs.
#[table(accessor = debug_setting)]
pub struct DebugSetting {
    #[primary_key]
    pub id: u8,
    pub level: u8,
}

/// One row at most, with id 0, which the owner writes with SQL. See rate.rs.
#[table(accessor = server_setting)]
pub struct ServerSetting {
    #[primary_key]
    pub id: u8,
    /// How often a fight moves on and players hear about it, in times a second.
    pub updates: u32,
}

/// What a player wrote to us.
#[table(accessor = report)]
pub struct Report {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    #[index(btree)]
    pub at: Timestamp,
    pub kind: ReportKind,
    pub text: String,
    pub client: String,
    pub version: String,
}
/// The log of one fight, as JSON, from a player who allows it. The row deletes itself after 30 days.
#[table(accessor = debug_log, scheduled(forget_log))]
pub struct DebugLog {
    #[primary_key]
    #[auto_inc]
    pub scheduled_id: u64,
    pub scheduled_at: ScheduleAt,
    #[index(btree)]
    pub at: Timestamp,
    pub client: String,
    pub version: String,
    pub log: String,
}
/// How much a player has sent since the first message. The row deletes itself an hour after that one, and nothing
/// connects it to what was sent.
#[table(accessor = sender, scheduled(forget_sender))]
pub struct Sender {
    #[primary_key]
    #[auto_inc]
    pub scheduled_id: u64,
    pub scheduled_at: ScheduleAt,
    #[unique]
    pub player: Identity,
    pub reports: u32,
    pub logs: u32,
}

/// Both seats of a room, or only the one that is taken, in order of side.
pub fn seats_of(ctx: &ReducerContext, room: u64) -> Vec<Seat> {
    let mut seats: Vec<Seat> = ctx.db.seat().room().filter(room).collect();
    seats.sort_by_key(|s| s.side);
    seats
}

pub fn read_fleet(bytes: &[u8]) -> Result<Fleet, String> {
    shared::decode(bytes).ok_or_else(|| "THIS FLEET IS FROM ANOTHER VERSION OF THE GAME".into())
}
pub fn fleet_row(ctx: &ReducerContext, player: Identity) -> Result<FleetRow, String> {
    ctx.db.fleet().player().find(player).ok_or_else(|| "YOU HAVE NO FLEET".into())
}
