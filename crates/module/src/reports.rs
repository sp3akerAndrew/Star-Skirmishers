//! Reports from players and logs of their fights. Only the owner reads them, with `spacetime sql`. No view shows them,
//! and a row does not tell who sent it.
use crate::tables::*;
use spacetimedb::{reducer, ReducerContext, ScheduleAt, SpacetimeType, Table, TimeDuration};

const HOUR: i64 = 3_600_000_000;
const REPORT_LETTERS: usize = 1000;
const LOG_BYTES: usize = 64 * 1024;
const REPORTS_KEPT: u64 = 5000;
const LOGS_KEPT: u64 = 500;
const LOG_LIFE: i64 = 30 * 24 * HOUR;
/// Per hour: what one player may send, and what all may send together. New players cost nothing, so only the second
/// limit really holds, and it keeps the database small.
const REPORT_LIMITS: (u32, u32) = (5, 60);
const LOG_LIMITS: (u32, u32) = (20, 300);

#[derive(SpacetimeType, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    Bug,
    Suggestion,
}

/// Counts one more for this player and for all players, or refuses.
fn count(ctx: &ReducerContext, limits: (u32, u32), pick: fn(&mut Sender) -> &mut u32) -> Result<(), String> {
    // The database itself stands for all players together.
    for (player, limit) in [(ctx.sender(), limits.0), (ctx.database_identity(), limits.1)] {
        let old = ctx.db.sender().player().find(player);
        let known = old.is_some();
        let mut row = old.unwrap_or(Sender { scheduled_id: 0, scheduled_at: later(ctx, HOUR), player, reports: 0, logs: 0 });
        let n = pick(&mut row);
        if *n >= limit {
            return Err("TOO MANY MESSAGES. TRY AGAIN IN AN HOUR.".into());
        }
        *n += 1;
        if known {
            ctx.db.sender().scheduled_id().update(row);
        } else {
            ctx.db.sender().insert(row);
        }
    }
    Ok(())
}
fn later(ctx: &ReducerContext, micros: i64) -> ScheduleAt {
    ScheduleAt::Time(ctx.timestamp + TimeDuration::from_micros(micros))
}
fn check_client(client: &str, version: &str) -> Result<(), String> {
    let plain = |t: &str, most| !t.is_empty() && t.len() <= most && t.bytes().all(|b| b.is_ascii_graphic() || b == b' ');
    if plain(client, 20) && plain(version, 40) { Ok(()) } else { Err("NO SUCH CLIENT".into()) }
}
// The server deletes a row once its time has come and the reducer below has run, so these two have nothing left to do.
#[reducer]
pub fn forget_sender(ctx: &ReducerContext, _row: Sender) -> Result<(), String> {
    only_the_server(ctx)
}
#[reducer]
pub fn forget_log(ctx: &ReducerContext, _row: DebugLog) -> Result<(), String> {
    only_the_server(ctx)
}
fn only_the_server(ctx: &ReducerContext) -> Result<(), String> {
    if ctx.sender() == ctx.database_identity() { Ok(()) } else { Err("NOT ALLOWED".into()) }
}

#[reducer]
pub fn send_report(ctx: &ReducerContext, kind: ReportKind, text: String, client: String, version: String) -> Result<(), String> {
    check_client(&client, &version)?;
    // Control characters could confuse the terminal that shows the text later.
    let text: String = text.trim().chars().filter(|c| *c == '\n' || !c.is_control()).collect();
    if text.is_empty() {
        return Err("WRITE SOMETHING FIRST".into());
    }
    if text.chars().count() > REPORT_LETTERS {
        return Err("THIS TEXT IS TOO LONG".into());
    }
    count(ctx, REPORT_LIMITS, |s| &mut s.reports)?;
    ctx.db.report().insert(Report { id: 0, at: ctx.timestamp, kind, text, client, version });
    if ctx.db.report().count() > REPORTS_KEPT {
        if let Some(oldest) = ctx.db.report().at().filter(..=ctx.timestamp).next() {
            ctx.db.report().id().delete(oldest.id);
        }
    }
    Ok(())
}

#[reducer]
pub fn send_debug_log(ctx: &ReducerContext, client: String, version: String, log: String) -> Result<(), String> {
    check_client(&client, &version)?;
    // Printable ASCII only, so that no log can confuse the terminal that shows it later.
    if log.is_empty() || log.len() > LOG_BYTES || !log.bytes().all(|b| (b' '..=b'~').contains(&b)) {
        return Err("THIS LOG CANNOT BE KEPT".into());
    }
    count(ctx, LOG_LIMITS, |s| &mut s.logs)?;
    ctx.db.debug_log().insert(DebugLog { scheduled_id: 0, scheduled_at: later(ctx, LOG_LIFE), at: ctx.timestamp, client, version, log });
    if ctx.db.debug_log().count() > LOGS_KEPT {
        if let Some(oldest) = ctx.db.debug_log().at().filter(..=ctx.timestamp).next() {
            ctx.db.debug_log().scheduled_id().delete(oldest.scheduled_id);
        }
    }
    Ok(())
}
