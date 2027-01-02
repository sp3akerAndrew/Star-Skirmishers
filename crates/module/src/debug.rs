//! What the module writes to its log, which the owner reads with `spacetime logs`.
use crate::tables::debug_setting;
use spacetimedb::ReducerContext;
use std::cell::RefCell;
use std::collections::HashMap;

/// Each level includes the ones before it. No row in the table means PROBLEMS.
pub const PROBLEMS: u8 = 0;
pub const EVENTS: u8 = 1;
pub const KEYS: u8 = 2;

/// The owner changes the level while the module runs, with SQL on the private table debug_setting.
pub fn note(ctx: &ReducerContext, level: u8, text: impl FnOnce() -> String) {
    if ctx.db.debug_setting().id().find(0).map_or(PROBLEMS, |s| s.level) >= level {
        log::info!("{}", text());
    }
}

const REPEAT_MICROS: i64 = 10_000_000;
thread_local! {
    static REPORTED: RefCell<HashMap<(u64, &'static str), i64>> = RefCell::default();
}

/// Logs a problem, but the same one at most every ten seconds, because a fight has 30 ticks a second or more.
pub fn report(ctx: &ReducerContext, room: u64, problem: &'static str, details: &str) {
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    let repeated = REPORTED.with_borrow_mut(|all| {
        if all.get(&(room, problem)).is_some_and(|last| (0..REPEAT_MICROS).contains(&(now - last))) {
            return true;
        }
        if all.len() > 200 {
            all.clear();
        }
        all.insert((room, problem), now);
        false
    });
    if !repeated {
        log::error!("{problem} room {room}: {details}");
    }
}

/// Checks something that must always be true. It only logs. An error inside a tick would undo the tick, and the next one
/// would fail in the same way, so the fight would stand still.
pub fn ensure(ctx: &ReducerContext, room: u64, ok: bool, rule: &'static str, details: impl FnOnce() -> String) {
    if !ok {
        report(ctx, room, rule, &format!("CHECK FAILED, {}", details()));
    }
}
