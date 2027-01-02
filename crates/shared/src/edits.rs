//! A player's design travels to the server as a list of changes, which the server repeats on its own copy of the fleet.
//! A changed client therefore cannot invent credits.
use crate::catalog::{Item, Kind};
use crate::fleet::{Fleet, Ship};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    BuyHull { slot: u8, hull: u8 },
    SellHull { slot: u8 },
    AddLevel { slot: u8, item: Item },
    RemoveLevel { slot: u8, item: Item },
    SwapKeys { slot: u8, first: Item, second: Item },
    Rename { slot: u8, name: String },
}
impl Edit {
    fn slot(&self) -> usize {
        match self {
            Edit::BuyHull { slot, .. } | Edit::SellHull { slot } | Edit::AddLevel { slot, .. } | Edit::RemoveLevel { slot, .. }
            | Edit::SwapKeys { slot, .. } | Edit::Rename { slot, .. } => usize::from(*slot),
        }
    }
}

pub const MAX_EDITS: usize = 1000;
pub const NAME_LENGTH: usize = 14;

pub fn name_allowed(name: &str) -> bool {
    name.len() <= NAME_LENGTH && name.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b' ' || c == b'-')
}

fn swap(ship: &mut Ship, first: Item, second: Item) -> Option<()> {
    let list = ship.slots(first.kind())?;
    let (i, j) = (list.iter().position(|k| *k == first)?, list.iter().position(|k| *k == second)?);
    list.swap(i, j);
    Some(())
}

fn apply(f: &mut Fleet, edit: &Edit) -> Result<(), String> {
    let slot = edit.slot();
    if slot >= f.ships.len() {
        return Err("NO SUCH SHIP SLOT".into());
    }
    if let Edit::BuyHull { hull, .. } = edit {
        return if f.purchase(slot, *hull) { Ok(()) } else { Err("CANNOT BUY THIS HULL".into()) };
    }
    let ship = f.ships[slot].as_mut().ok_or("SELECT A HULL")?;
    match edit {
        Edit::BuyHull { .. } => {}
        Edit::SellHull { .. } => {
            f.sell(slot);
        }
        Edit::AddLevel { item, .. } | Edit::RemoveLevel { item, .. } => {
            let up = matches!(edit, Edit::AddLevel { .. });
            if let Some(why) = f.reason(slot, *item, up) {
                return Err(why);
            }
            f.change_level(slot, *item, up);
        }
        Edit::SwapKeys { first, second, .. } => swap(ship, *first, *second).ok_or("CANNOT SWAP THESE KEYS")?,
        Edit::Rename { name, .. } => {
            if !name_allowed(name) {
                return Err("SHIP NAME NOT ALLOWED".into());
            }
            ship.name.clone_from(name);
        }
    }
    Ok(())
}

/// The fleet that a list of changes leads to, or why it is not allowed.
pub fn design(base: &Fleet, edits: &[Edit], lead: usize) -> Result<Fleet, String> {
    if edits.len() > MAX_EDITS {
        return Err("TOO MANY CHANGES".into());
    }
    let mut f = base.clone();
    for edit in edits {
        apply(&mut f, edit)?;
    }
    if let Some(why) = f.problem() {
        return Err(why);
    }
    if f.ship(lead).is_none() {
        return Err("CHOOSE A LEAD SHIP".into());
    }
    Ok(f)
}

/// The changes that turn the fleet from the start of the phase into the one in the bay.
pub fn fleet_edits(from: &Fleet, to: &Fleet) -> Result<Vec<Edit>, String> {
    let mut f = from.clone();
    let mut edits = Vec::new();
    let mut act = |f: &mut Fleet, edit: Edit| -> Result<(), String> {
        apply(f, &edit).map_err(|_| "THIS FLEET CANNOT BE SENT".to_string())?;
        edits.push(edit);
        Ok(())
    };
    // Sales first, so that the credits are there for the purchases.
    for (i, b) in to.ships.iter().enumerate() {
        let slot = i as u8;
        let Some(old) = f.ship(i).cloned() else { continue };
        match b {
            Some(b) if b.old => {
                for (item, _) in old.paid.iter() {
                    // An old level that was sold and bought back has been paid for twice.
                    let keep = b.paid[item].min(b.levels[item]);
                    for _ in keep..old.levels[item] {
                        act(&mut f, Edit::RemoveLevel { slot, item })?;
                    }
                }
            }
            _ => act(&mut f, Edit::SellHull { slot })?,
        }
    }
    for (i, b) in to.ships.iter().enumerate() {
        let slot = i as u8;
        let Some(b) = b else { continue };
        if f.ship(i).is_none() {
            act(&mut f, Edit::BuyHull { slot, hull: b.id })?;
        }
        let have = f.ship(i).map(|s| s.levels).unwrap_or_default();
        for item in b.w.iter().chain(&b.a).copied().chain(b.levels.iter().map(|(k, _)| k).filter(|k| k.kind() == Kind::System)) {
            for _ in have[item]..b.levels[item] {
                act(&mut f, Edit::AddLevel { slot, item })?;
            }
        }
        for weapons in [true, false] {
            let want = if weapons { &b.w } else { &b.a };
            for (k, &second) in want.iter().enumerate() {
                let first = f.ship(i).and_then(|s| if weapons { s.w.get(k) } else { s.a.get(k) }).copied();
                let first = first.ok_or("THIS FLEET CANNOT BE SENT")?;
                if first != second {
                    act(&mut f, Edit::SwapKeys { slot, first, second })?;
                }
            }
        }
        let name: String = b.name.to_uppercase().chars().filter(|c| c.is_ascii() && name_allowed(&c.to_string())).take(NAME_LENGTH).collect();
        if f.ship(i).is_some_and(|s| s.name != name) {
            act(&mut f, Edit::Rename { slot, name })?;
        }
    }
    if f.cash == to.cash { Ok(edits) } else { Err("THIS FLEET CANNOT BE SENT".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ALL;

    #[test]
    fn repeats_any_design_made_in_the_bay() {
        let mut seed = 7u32;
        let mut random = |n: usize| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as usize % n
        };
        let mut sent = 0;
        for game in 0..200 {
            let mut base = Fleet::standard(game % 4);
            for _ in 0..5 {
                base.cash += 1000 + 50 * random(5) as i32;
                let mut f = base.clone();
                for _ in 0..90 {
                    let (slot, what) = (random(6), random(20));
                    match (f.ships[slot].as_mut(), what) {
                        (None, _) => {
                            if random(3) == 0 {
                                f.purchase(slot, random(3) as u8);
                            }
                        }
                        (Some(_), 0) => {
                            f.sell(slot);
                        }
                        (Some(s), 1) => s.name = ["ACE-1", "", "NO 7"][random(3)].into(),
                        (Some(s), 2) => s.w.reverse(),
                        (Some(s), 3) if s.a.len() > 1 => s.a.rotate_left(1),
                        _ => {
                            f.change_level(slot, ALL[random(ALL.len())], what < 14);
                        }
                    }
                }
                for i in 0..6 {
                    if f.ship(i).is_some_and(|s| s.w.is_empty()) {
                        f.sell(i);
                    }
                }
                if f.problem().is_some() {
                    continue;
                }
                let edits = fleet_edits(&base, &f).unwrap();
                let mut got = design(&base, &edits, f.first().unwrap()).unwrap();
                got.commit();
                f.commit();
                assert_eq!(got, f);
                sent += 1;
                base = f;
            }
        }
        assert!(sent > 500, "{sent}");
    }
}
