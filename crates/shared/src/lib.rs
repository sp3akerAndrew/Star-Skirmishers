//! The rules of the game: equipment, fleets, combat and the computer pilot. Nothing here knows about a screen, a clock
//! or a network.
pub mod catalog;
pub mod combat;
pub mod cpu;
pub mod edits;
pub mod fleet;
pub mod math;
pub mod sight;

include!(concat!(env!("OUT_DIR"), "/version.rs"));

/// How many steps past the server's last news a player may send keys for. The server accepts slightly more.
pub const MAX_LEAD: u32 = 180;
/// Thrust, two turns, four weapons, two abilities, jump, the third ability and reverse.
pub const KEY_COUNT: u32 = 12;

pub fn encode<T: serde::Serialize>(value: &T) -> Vec<u8> {
    postcard::to_allocvec(value).expect("plain data can always be written")
}

pub fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    postcard::from_bytes(bytes).ok()
}
