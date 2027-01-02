//! How many times a second the server plays a fight on and tells both players. The owner chooses it with SQL on the private
//! table server_setting. Without a row it is the usual rate, which suits a server that is shared and paid for by use.
use crate::fight::STEPS_PER_SECOND;
use crate::tables::{server_setting, server_setting__view};
use spacetimedb::{AnonymousViewContext, ReducerContext};

pub const USUAL: u32 = 30;
/// More would change nothing, because the fight has only this many steps a second.
const MOST: u32 = STEPS_PER_SECOND as u32;
const LEAST: u32 = 10;

fn within_limits(chosen: Option<u32>) -> u32 {
    chosen.map_or(USUAL, |r| r.clamp(LEAST, MOST))
}
pub fn updates(ctx: &ReducerContext) -> u32 {
    within_limits(ctx.db.server_setting().id().find(0).map(|s| s.updates))
}
pub fn updates_shown(ctx: &AnonymousViewContext) -> u32 {
    within_limits(ctx.db.server_setting().id().find(0).map(|s| s.updates))
}
