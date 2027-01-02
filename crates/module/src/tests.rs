//! The tests of the JavaScript module, for this one. Each call is its own transaction, as it would be from a client.
use crate::fight::{fight_tick, forget_fights};
use crate::reports::{send_debug_log, send_report, ReportKind};
use crate::tables::*;
use crate::*;
use shared::catalog::Item::{self, *};
use shared::combat::{Game, Keys, JUMP, LEFT, THRUST};
use shared::cpu::autopilot;
use shared::fleet::{Fleet, TIE};
use shared::sight::{Foe, Sight};
use spacetimedb::test_utils::{TestAuth, TestContext};
use spacetimedb::{ConnectionId, ScheduleAt, TimeDuration};

type Outcome = Result<(), String>;
const SECOND: i64 = 1_000_000;
const THRUSTING: u16 = 1 << THRUST;
const TURNING: u16 = 1 << LEFT;
const WEAPON: u16 = 1 << 3;
const ABILITY: u16 = 1 << 7;

struct Player(&'static str, u128);
const ANN: Player = Player("ann", 1);
const ANN_TAB: Player = Player("ann", 2);
const BOB: Player = Player("bob", 3);
const CAT: Player = Player("cat", 4);
const PILOTS: [Player; 2] = [ANN, BOB];
impl Player {
    fn auth(&self) -> TestAuth {
        let payload = format!(r#"{{"iss":"test","sub":"{}"}}"#, self.0);
        TestAuth::from_jwt_payload(payload, ConnectionId::from_u128(self.1)).expect("a valid player")
    }
}

struct Server(TestContext);
impl Server {
    fn new() -> Server {
        forget_fights();
        Server(TestContext::new().expect("a test database"))
    }
    fn call(&self, p: Player, f: impl FnOnce(&ReducerContext) -> Outcome) -> Outcome {
        self.0.with_reducer_tx(p.auth(), f)
    }
    fn system(&self, f: impl FnOnce(&ReducerContext) -> Outcome) -> Outcome {
        self.0.with_reducer_tx(TestAuth::internal(), f)
    }
    fn all(&self, f: impl Fn(&ReducerContext) -> Outcome) {
        for p in PILOTS {
            self.call(p, &f).unwrap();
        }
    }
    fn view<T>(&self, p: Player, f: impl FnOnce(&ViewContext) -> T) -> T {
        f(&self.0.view_context(p.auth()))
    }
    fn room(&self, p: Player) -> Room {
        self.view(p, my_room).expect("a room")
    }
    fn seats(&self, p: Player) -> Vec<SeatInfo> {
        self.view(p, my_seats)
    }
    fn base(&self, p: Player) -> Fleet {
        read_fleet(&self.view(p, my_fleet).expect("a fleet").base).unwrap()
    }
    fn draft(&self, p: Player) -> Fleet {
        read_fleet(&self.view(p, my_fleet).expect("a fleet").draft).unwrap()
    }
    fn sight(&self, p: Player) -> Sight {
        shared::decode(&self.view(p, my_snapshot).expect("a snapshot").sight).unwrap()
    }
    fn fight(&self) -> Fight {
        self.0.db.fight().iter().next().expect("a fight")
    }
    fn saved(&self) -> Checkpoint {
        self.0.db.checkpoint().iter().next().expect("a saved fight")
    }

    fn create(&self, p: Player, name: &str) -> Outcome {
        self.call(p, |c| create_room(c, shared::VERSION, name.into()))
    }
    fn join(&self, p: Player, code: &str) -> Outcome {
        self.call(p, |c| join_room(c, shared::VERSION, String::new(), code.into()))
    }
    fn submit(&self, p: Player, edits: &[Edit], lead: u8) -> Outcome {
        self.call(p, |c| submit_fleet(c, encode(&edits.to_vec()), lead))
    }
    fn finish(&self, winner: Option<u8>) {
        let id = self.room(ANN).id;
        self.system(|c| finish_skirmish(c, id, winner)).unwrap();
    }
    fn begin(&self) {
        self.all(|c| {
            on_connect(c);
            Ok(())
        });
        self.create(ANN, "").unwrap();
        self.join(BOB, &self.room(ANN).code).unwrap();
        self.call(ANN, |c| pick_faction(c, 0)).unwrap();
        self.call(BOB, |c| pick_faction(c, 1)).unwrap();
    }
    fn battle(&self, a: &[Edit], b: &[Edit]) {
        self.begin();
        self.submit(ANN, a, 0).unwrap();
        self.submit(BOB, b, 0).unwrap();
    }
    fn wait(&self, micros: i64) {
        self.0.clock.advance(TimeDuration::from_micros(micros));
    }
    fn fire_away_timers(&self) {
        for t in self.0.db.away_timer().iter().collect::<Vec<_>>() {
            if !matches!(t.scheduled_at, ScheduleAt::Time(at) if at > self.0.clock.now()) {
                self.system(|c| {
                    c.db.away_timer().scheduled_id().delete(t.scheduled_id);
                    away_too_long(c, t)
                })
                .unwrap();
            }
        }
    }
    fn tick(&self) {
        let timer = self.0.db.fight_timer().iter().next();
        if let Some(timer) = timer {
            self.system(|c| fight_tick(c, timer)).unwrap();
        }
    }
    /// Runs exactly this many steps, four per tick.
    fn steps(&self, n: u32) {
        let mut left = n;
        while left > 0 {
            let (f, now) = (self.fight(), left.min(4));
            let due = i64::from(f.step - f.clock_step + now) * SECOND;
            self.0.clock.set(f.clock_at + TimeDuration::from_micros((due + 119) / 120));
            self.tick();
            left -= now;
        }
    }
    fn send(&self, p: Player, first: u32, keys: &[u16]) -> Outcome {
        self.call(p, |c| send_input(c, first, keys.to_vec()))
    }
    fn hold(&self, p: Player, keys: u16, n: u32) {
        self.send(p, self.fight().step, &vec![keys; n as usize]).unwrap();
    }
    /// Changes the saved fight and makes the module load it.
    fn rig(&self, change: impl FnOnce(&mut Game)) {
        let row = self.saved();
        let mut game = Game::load(&row.game).unwrap();
        change(&mut game);
        self.system(|c| {
            c.db.checkpoint().room().update(Checkpoint { game: game.save(), ..row });
            Ok(())
        })
        .unwrap();
        forget_fights();
    }
    fn no_fight_left(&self) {
        let db = &self.0.db;
        let rows = [db.fight().count(), db.checkpoint().count(), db.pilot_input().count(), db.snapshot().count(), db.fight_timer().count()];
        assert_eq!(rows, [0; 5]);
    }
    fn nothing_left(&self) {
        let db = &self.0.db;
        assert_eq!([db.room().count(), db.seat().count(), db.fleet().count(), db.away_timer().count()], [0; 4]);
        self.no_fight_left();
    }
}

fn buy(slot: u8, hull: u8) -> Edit {
    Edit::BuyHull { slot, hull }
}
fn add(slot: u8, item: Item) -> Edit {
    Edit::AddLevel { slot, item }
}
fn ship(slot: u8, hull: u8, items: &[Item]) -> Vec<Edit> {
    std::iter::once(buy(slot, hull)).chain(items.iter().map(|i| add(slot, *i))).collect()
}
fn starter() -> Vec<Edit> {
    ship(0, 0, &[W1])
}
fn two_ships() -> Vec<Edit> {
    [ship(0, 0, &[W1]), ship(1, 0, &[W1])].concat()
}
#[track_caller]
fn refuses(outcome: Outcome, why: &str) {
    let error = outcome.expect_err(why);
    assert!(error.contains(why), "{error} instead of {why}");
}

#[test]
fn plays_a_full_match_with_the_right_income_then_a_rematch() {
    let s = Server::new();
    s.begin();
    assert_eq!((s.room(ANN).phase, s.base(ANN).cash), (Phase::Design, 1000));
    s.submit(ANN, &starter(), 0).unwrap();
    assert_eq!(s.room(ANN).phase, Phase::Design);
    s.submit(BOB, &starter(), 0).unwrap();
    assert_eq!(s.room(BOB).phase, Phase::Fight);
    assert_eq!(s.base(ANN).cash, 650);
    assert!(s.base(ANN).ship(0).unwrap().old);
    s.finish(Some(0));
    assert_eq!(s.room(ANN).phase, Phase::Results);
    s.call(ANN, next_skirmish).unwrap();
    assert_eq!(s.room(ANN).phase, Phase::Results);
    s.call(BOB, next_skirmish).unwrap();
    assert_eq!([s.base(ANN).cash, s.base(BOB).cash], [1750, 1650]);
    for winner in [1, 0, 1, 1] {
        for p in PILOTS {
            s.submit(p, &[], 0).unwrap();
        }
        s.finish(Some(winner));
        assert_eq!(s.room(ANN).phase, Phase::Results);
        if s.room(ANN).history.len() < 5 {
            s.all(next_skirmish);
        }
    }
    assert_eq!(s.room(BOB).history, [0, 1, 0, 1, 1]);
    s.all(next_skirmish);
    assert_eq!(s.room(ANN).phase, Phase::Factions);
    assert!(s.room(ANN).history.is_empty() && s.view(ANN, my_fleet).is_none());
    s.all(|c| pick_faction(c, 1));
    assert_eq!(s.base(ANN).cash, 1000);
}

#[test]
fn counts_a_tie_without_a_point_and_pays_both_players() {
    let s = Server::new();
    s.begin();
    s.submit(ANN, &[ship(0, 0, &[W1]), ship(1, 0, &[W6])].concat(), 0).unwrap();
    s.submit(BOB, &starter(), 0).unwrap();
    let before = s.base(ANN);
    s.finish(None);
    assert_eq!((s.room(ANN).phase, s.room(ANN).history), (Phase::Results, vec![TIE]));
    s.all(next_skirmish);
    assert_eq!(s.base(ANN).cash, before.cash + 1000);
    s.submit(ANN, &[], 1).unwrap();
    s.submit(BOB, &[], 0).unwrap();
    assert_eq!((s.room(ANN).phase, s.view(ANN, my_fleet).unwrap().lead), (Phase::Fight, 1));
    s.finish(Some(1));
    s.all(next_skirmish);
    assert_eq!(s.room(ANN).history, [TIE, 1]);
    assert_eq!(s.base(ANN).cash, before.cash + 2000);
}

#[test]
fn refuses_illegal_designs_and_leaves_the_fleet_unchanged() {
    let s = Server::new();
    s.begin();
    let untouched = s.view(ANN, my_fleet).unwrap();
    let with = |more: Edit| [starter(), vec![more]].concat();
    let bad: Vec<(&str, Vec<Edit>, u8)> = vec![
        ("ADD A HULL FIRST", vec![], 0),
        ("ARM SHIP 1 FIRST", vec![buy(0, 0)], 0),
        ("SELECT A HULL", vec![add(0, W1)], 0),
        ("CANNOT BUY THIS HULL", vec![buy(0, 9)], 0),
        ("CANNOT BUY THIS HULL", vec![buy(0, 0), buy(0, 1)], 0),
        ("CANNOT BUY THIS HULL", (0..5).map(|i| buy(i, 0)).collect(), 0),
        ("NO SUCH SHIP SLOT", vec![buy(6, 0)], 0),
        ("WEAPON SLOTS FULL", ship(0, 0, &[W1, W2, W3]), 0),
        ("MORE CR", ship(0, 0, &[W1, W1, W1, W1]), 0),
        ("NOT INSTALLED", vec![buy(0, 0), Edit::RemoveLevel { slot: 0, item: W1 }], 0),
        ("FREE FACTION SYSTEM", vec![buy(0, 0), Edit::RemoveLevel { slot: 0, item: S7 }], 0),
        ("CANNOT SWAP", with(Edit::SwapKeys { slot: 0, first: W1, second: W2 }), 0),
        ("SHIP NAME", with(Edit::Rename { slot: 0, name: "<b>hi</b>".into() }), 0),
        ("CHOOSE A LEAD SHIP", starter(), 1),
        ("CHOOSE A LEAD SHIP", starter(), 200),
        ("TOO MANY CHANGES", vec![Edit::SellHull { slot: 0 }; 1001], 0),
    ];
    for (why, edits, lead) in bad {
        refuses(s.submit(ANN, &edits, lead), why);
        let now = s.view(ANN, my_fleet).unwrap();
        assert!(now.base == untouched.base && now.draft == untouched.draft && now.lead == untouched.lead, "{why}");
    }
    refuses(s.call(ANN, |c| submit_fleet(c, vec![200, 200, 200], 0)), "CANNOT BE READ");
}

#[test]
fn repeats_changes_from_the_start_of_the_phase() {
    let s = Server::new();
    s.begin();
    let edits = [
        ship(0, 0, &[W1, W6]),
        vec![Edit::SwapKeys { slot: 0, first: W1, second: W6 }, Edit::Rename { slot: 0, name: "ACE-1".into() }],
    ]
    .concat();
    s.submit(ANN, &edits, 0).unwrap();
    s.submit(ANN, &edits, 0).unwrap();
    let draft = s.draft(ANN);
    let built = draft.ship(0).unwrap();
    assert_eq!((draft.cash, &built.w, built.name.as_str()), (550, &vec![W6, W1], "ACE-1"));
    s.call(ANN, unready).unwrap();
    s.submit(BOB, &starter(), 0).unwrap();
    assert_eq!(s.room(ANN).phase, Phase::Design);
    s.submit(ANN, &starter(), 0).unwrap();
    assert_eq!(s.room(ANN).phase, Phase::Fight);
    // Committed purchases refund half.
    s.finish(Some(0));
    s.all(next_skirmish);
    s.submit(ANN, &[vec![Edit::SellHull { slot: 0 }], starter()].concat(), 0).unwrap();
    assert_eq!(s.draft(ANN).cash, 650 + 1100 + 175 - 350);
}

#[test]
fn keeps_picks_fleets_and_other_rooms_private() {
    let s = Server::new();
    s.create(ANN, " ann ").unwrap();
    s.join(BOB, &format!(" {}", s.room(ANN).code.to_lowercase())).unwrap();
    let names: Vec<_> = s.seats(BOB).into_iter().map(|q| (q.side, q.me, q.name)).collect();
    assert_eq!(names, [(0, false, "ANN".to_string()), (1, true, "PILOT 2".to_string())]);
    s.call(ANN, |c| pick_faction(c, 2)).unwrap();
    assert!(s.seats(BOB)[0].ready && s.seats(BOB)[0].faction.is_none());
    assert_eq!(s.seats(ANN)[0].faction, Some(2));
    s.call(BOB, |c| pick_faction(c, 1)).unwrap();
    assert_eq!(s.seats(BOB)[0].faction, Some(2));
    s.submit(ANN, &starter(), 0).unwrap();
    assert_eq!(s.draft(BOB).count(), 0);
    assert!(s.view(CAT, my_room).is_none() && s.view(CAT, my_fleet).is_none() && s.view(CAT, my_snapshot).is_none() && s.seats(CAT).is_empty());
}

#[test]
fn checks_entry_to_rooms_and_the_phase() {
    let s = Server::new();
    refuses(s.call(ANN, |c| create_room(c, shared::VERSION ^ 1, String::new())), "LATEST VERSION");
    refuses(s.create(ANN, "<script>"), "NAME NOT ALLOWED");
    s.create(ANN, "").unwrap();
    let code = s.room(ANN).code;
    assert!(code.len() == 5 && code.bytes().all(|c| b"23456789ABCDEFGHJKMNPQRSTUVWXYZ".contains(&c)));
    refuses(s.create(ANN, ""), "ALREADY IN A MATCH");
    refuses(s.join(ANN, &code), "ALREADY IN A MATCH");
    refuses(s.join(BOB, "NOPE"), "NO ROOM");
    refuses(s.call(ANN, |c| pick_faction(c, 0)), "NOT POSSIBLE");
    refuses(s.submit(BOB, &[], 0), "NOT IN A MATCH");
    s.join(BOB, &code).unwrap();
    refuses(s.join(CAT, &code), "ROOM IS FULL");
    refuses(s.call(ANN, |c| pick_faction(c, 4)), "NO SUCH FACTION");
    refuses(s.call(ANN, next_skirmish), "NOT POSSIBLE");
}

#[test]
fn ends_the_match_when_a_player_leaves() {
    let s = Server::new();
    s.begin();
    s.call(ANN, leave_match).unwrap();
    let r = s.room(BOB);
    assert_eq!((r.phase, r.winner, r.ending), (Phase::Over, Some(1), Some(Ending::Left)));
    s.call(BOB, leave_match).unwrap();
    s.nothing_left();
}

#[test]
fn keeps_the_winner_of_a_decided_match_who_leaves_later() {
    for later in [Phase::Results, Phase::Design, Phase::Fight] {
        let s = Server::new();
        s.battle(&starter(), &starter());
        s.finish(Some(0));
        for _ in 0..2 {
            s.all(next_skirmish);
            s.submit(ANN, &[], 0).unwrap();
            s.submit(BOB, &[], 0).unwrap();
            s.finish(Some(0));
        }
        if later != Phase::Results {
            s.all(next_skirmish);
        }
        if later == Phase::Fight {
            s.submit(ANN, &[], 0).unwrap();
            s.submit(BOB, &[], 0).unwrap();
        }
        assert_eq!(s.room(ANN).phase, later);
        s.call(ANN, leave_match).unwrap();
        let r = s.room(BOB);
        assert_eq!((r.phase, r.winner, r.ending), (Phase::Over, Some(0), Some(Ending::Finished)));
    }
}

fn disconnect(c: &ReducerContext) -> Outcome {
    on_disconnect(c);
    Ok(())
}
fn connect(c: &ReducerContext) -> Outcome {
    on_connect(c);
    Ok(())
}

#[test]
fn names_no_winner_when_both_players_lose_their_connection() {
    let s = Server::new();
    s.begin();
    s.call(ANN, disconnect).unwrap();
    s.wait(5 * SECOND);
    s.call(BOB, disconnect).unwrap();
    s.wait(25 * SECOND);
    s.fire_away_timers();
    assert!(s.view(ANN, my_room).is_none());
    let r = s.room(BOB);
    assert_eq!((r.phase, r.winner, r.ending), (Phase::Over, None, Some(Ending::Disconnected)));
    s.wait(5 * SECOND);
    s.fire_away_timers();
    s.nothing_left();
}

#[test]
fn forfeits_after_30_seconds_away_but_not_for_a_quick_return_or_a_second_window() {
    let s = Server::new();
    s.begin();
    s.call(ANN_TAB, connect).unwrap();
    s.call(ANN, disconnect).unwrap();
    assert!(s.seats(BOB)[0].away_until.is_none());
    s.call(ANN_TAB, disconnect).unwrap();
    assert_eq!(s.seats(BOB)[0].away_until, Some(s.0.clock.now() + TimeDuration::from_micros(30 * SECOND)));
    s.wait(29 * SECOND);
    s.fire_away_timers();
    s.call(ANN, connect).unwrap();
    assert!(s.seats(BOB)[0].away_until.is_none());
    s.wait(60 * SECOND);
    s.fire_away_timers();
    assert_eq!(s.room(ANN).phase, Phase::Design);
    s.call(ANN, disconnect).unwrap();
    s.wait(30 * SECOND);
    s.fire_away_timers();
    assert!(s.view(ANN, my_room).is_none());
    assert_eq!((s.room(BOB).winner, s.room(BOB).ending), (Some(1), Some(Ending::Disconnected)));
    refuses(
        s.call(BOB, |c| {
            let at = ScheduleAt::Time(c.timestamp);
            away_too_long(c, AwayTimer { scheduled_id: 0, scheduled_at: at, player: c.sender() })
        }),
        "NOT ALLOWED",
    );
}

#[test]
fn plays_whole_fights_exactly_like_the_local_game_even_when_module_memory_is_lost() {
    let s = Server::new();
    s.battle(&[ship(0, 0, &[W1]), ship(1, 2, &[W14])].concat(), &[ship(0, 2, &[W2]), ship(1, 0, &[W7])].concat());
    // The same fight in the plain game, flown by the computer pilots.
    let mut local = Game::load(&s.saved().game).unwrap();
    let (mut replaced, mut ticks) = (0, 0);
    while s.room(ANN).phase == Phase::Fight {
        let first = s.fight().step;
        let mut keys = [Vec::new(), Vec::new()];
        for _ in 0..4 {
            if local.done || !local.need.is_empty() {
                break;
            }
            let pair = [0, 1].map(|side| autopilot(&mut local, side, 2) & 0x7ff);
            for side in 0..2 {
                keys[side].push(pair[side] as u16);
            }
            local.step(&pair);
            local.events.clear();
        }
        for (p, keys) in PILOTS.into_iter().zip(&keys) {
            s.send(p, first, keys).unwrap();
        }
        ticks += 1;
        if ticks % 17 == 0 {
            forget_fights();
        }
        s.steps(4);
        if !local.need.is_empty() {
            assert_eq!(s.saved().game, local.save());
            assert_eq!(s.0.db.fight_timer().count(), 0);
            for side in local.need.clone() {
                let slot = local.reserves(side.into()).next().unwrap().slot;
                let p = if side == 0 { ANN } else { BOB };
                s.call(p, |c| choose_replacement(c, slot)).unwrap();
                assert!(local.replace(side, slot.into()));
                replaced += 1;
            }
            assert_eq!(s.saved().game, local.save());
        }
        assert!(ticks < 30_000, "the fight never ended");
    }
    assert!(local.done && replaced > 0);
    assert_eq!(s.room(ANN).history, [local.winner.unwrap()]);
    for (side, p) in PILOTS.into_iter().enumerate() {
        for (slot, built) in s.base(p).ships.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?))) {
            assert_eq!(built.kills, local.pilot(side, slot).unwrap().build.kills);
        }
    }
    s.no_fight_left();
}

#[test]
fn counts_down_follows_the_clock_and_does_not_race_after_a_stall() {
    let s = Server::new();
    s.battle(&two_ships(), &two_ships());
    assert_eq!(s.view(ANN, my_snapshot).unwrap().starts_at, s.0.clock.now() + TimeDuration::from_micros(2_500_000));
    for (micros, step) in [(2_499_000, 0), (101_000, 12), (60_000_000, 72), (100_000, 84)] {
        s.wait(micros);
        s.tick();
        assert_eq!(s.fight().step, step);
    }
    let timer = s.0.db.fight_timer().iter().next().unwrap();
    refuses(s.call(ANN, |c| fight_tick(c, timer)), "NOT ALLOWED");
}

#[test]
fn uses_keys_at_their_step_holds_late_ones_and_refuses_bad_ones() {
    let s = Server::new();
    s.battle(&two_ships(), &two_ships());
    s.send(ANN, 2, &[THRUSTING]).unwrap();
    s.steps(4);
    let me = s.sight(ANN).me;
    assert!(me.keys == Keys::from(THRUSTING) && me.thrust && s.sight(BOB).me.keys == 0);
    s.steps(28);
    assert_eq!(s.sight(ANN).me.keys, Keys::from(THRUSTING));
    s.steps(4);
    assert_eq!(s.sight(ANN).me.keys, 0);
    // Only the part that is still ahead counts.
    s.send(ANN, 34, &[1, 1, 6, 6]).unwrap();
    let mut firsts: Vec<u32> = s.0.db.pilot_input().iter().map(|r| r.first).collect();
    firsts.sort_unstable();
    assert_eq!(firsts, [2, 36]);
    s.send(ANN, 0, &[1]).unwrap();
    s.steps(4);
    assert_eq!(s.sight(ANN).me.keys, 6);
    let step = s.fight().step;
    refuses(s.send(ANN, step, &[1 << shared::KEY_COUNT]), "NO SUCH KEY");
    refuses(s.send(ANN, step, &[]), "OUT OF RANGE");
    refuses(s.send(ANN, step, &[0; 61]), "OUT OF RANGE");
    refuses(s.send(ANN, step + 241, &[0]), "OUT OF RANGE");
    refuses((0..500).try_for_each(|_| s.send(ANN, step + 5, &[0])), "TOO MANY KEYS");
    // Old keys are removed with each full save.
    s.steps(120);
    assert_eq!(s.0.db.pilot_input().count(), 0);
}

#[test]
fn follows_keys_that_always_arrive_too_late_and_lets_go_when_they_stop() {
    let s = Server::new();
    s.battle(&two_ships(), &two_ships());
    s.steps(8);
    let mut turned = 0;
    for _ in 0..60 {
        s.send(ANN, s.fight().step - 4, &[TURNING; 4]).unwrap();
        let before = s.sight(ANN).me.angle;
        s.steps(4);
        turned += u32::from(s.sight(ANN).me.angle != before);
    }
    assert!(turned >= 57, "{turned}");
    s.send(ANN, s.fight().step - 4, &[TURNING, TURNING, TURNING, 0]).unwrap();
    s.steps(4);
    assert_eq!(s.sight(ANN).me.keys, 0);
    // The last of several late batches counts, and only until keys on time take over.
    let step = s.fight().step;
    s.send(ANN, 0, &[TURNING; 4]).unwrap();
    s.send(ANN, 4, &[THRUSTING; 4]).unwrap();
    s.send(ANN, step + 2, &[WEAPON; 2]).unwrap();
    s.steps(1);
    assert_eq!(s.sight(ANN).me.keys, Keys::from(THRUSTING));
    s.steps(3);
    assert_eq!(s.sight(ANN).me.keys, Keys::from(WEAPON));
}

#[test]
fn plays_late_keys_the_same_way_again_after_module_memory_is_lost() {
    let run = |forget: bool| {
        let s = Server::new();
        s.battle(&two_ships(), &two_ships());
        for n in 0..50 {
            if s.fight().step >= 4 {
                s.send(ANN, s.fight().step - 4, &[if n % 9 < 5 { TURNING | THRUSTING } else { THRUSTING }; 4]).unwrap();
            }
            s.steps(4);
            if forget {
                forget_fights();
            }
        }
        let me = s.sight(ANN).me;
        (me.x, me.y, me.angle, me.keys)
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn stops_for_replacements_until_every_player_who_needs_one_has_chosen() {
    let s = Server::new();
    s.battle(&two_ships(), &two_ships());
    refuses(s.call(ANN, |c| choose_replacement(c, 1)), "DO NOT NEED");
    s.steps(8);
    s.rig(|g| (0..2).for_each(|i| g.ship_mut(i).jump = 0.01));
    s.steps(4);
    let seen = s.sight(ANN);
    assert!(seen.need == [0, 1] && seen.me.exited && seen.foe == Foe::Escaped);
    assert_eq!(seen.reserves.iter().map(|r| r.slot).collect::<Vec<_>>(), [1]);
    let step = s.fight().step;
    s.send(ANN, step, &[THRUSTING]).unwrap();
    assert_eq!(s.0.db.pilot_input().count(), 0);
    for slot in [0, 2, 9] {
        refuses(s.call(ANN, |c| choose_replacement(c, slot)), "CANNOT FLY");
    }
    s.call(ANN, |c| choose_replacement(c, 1)).unwrap();
    assert_eq!(s.sight(BOB).need, [1]);
    assert_eq!(s.0.db.fight_timer().count(), 0);
    forget_fights();
    s.call(BOB, |c| choose_replacement(c, 1)).unwrap();
    let seen = s.sight(BOB);
    assert!(seen.need.is_empty() && seen.me.slot == 1 && !seen.me.exited && matches!(seen.foe, Foe::Visible(_)));
    // Keys from before the countdown no longer count.
    s.send(ANN, step - 4, &[THRUSTING; 4]).unwrap();
    assert_eq!(s.0.db.pilot_input().count(), 0);
    s.steps(8);
    assert_eq!(s.fight().step, step + 8);
    // The jump key works, and the ship that escaped can come back.
    s.hold(ANN, 1 << JUMP, 60);
    s.steps(60);
    assert!(matches!(s.sight(BOB).foe, Foe::Visible(f) if f.jump > 4.0));
    s.steps(560);
    assert_eq!(s.sight(BOB).need, [0]);
    assert_eq!(s.sight(ANN).reserves.iter().map(|r| r.slot).collect::<Vec<_>>(), [0]);
}

#[test]
fn shows_a_tie_after_mutual_destruction() {
    let s = Server::new();
    s.battle(&starter(), &starter());
    s.rig(|g| (0..2).for_each(|i| g.ship_mut(i).hp = 0.0));
    s.steps(4);
    let seen = s.sight(ANN);
    assert!(seen.foe == Foe::Destroyed && seen.after == Some(357) && seen.losses.len() == 2);
    // Saved in the same call, so the ships stay destroyed after a restart.
    assert_eq!(s.saved().step, s.fight().step);
    s.steps(356);
    assert_eq!(s.room(ANN).phase, Phase::Fight);
    s.steps(4);
    s.send(ANN, 360, &[THRUSTING]).unwrap();
    assert_eq!((s.room(ANN).phase, s.room(ANN).history), (Phase::Results, vec![TIE]));
    s.all(next_skirmish);
    assert_eq!(s.base(ANN).ship(0).unwrap().kills, 1);
    s.no_fight_left();
}

#[test]
fn shows_equipment_once_used_and_the_stage_of_damage() {
    let s = Server::new();
    s.battle(&ship(0, 0, &[W6, W1]), &starter());
    s.steps(4);
    let foe = |s: &Server| match s.sight(BOB).foe {
        Foe::Visible(f) => f,
        other => panic!("{other:?}"),
    };
    assert!(foe(&s).used == 0 && foe(&s).turret.is_none());
    s.hold(ANN, WEAPON << 1, 4);
    s.steps(4);
    assert_eq!(foe(&s).used, W1.bit());
    assert!(s.sight(BOB).shots.iter().any(|p| p.side == 0));
    let full = f64::from(s.sight(ANN).me.hp);
    for (percent, stage) in [(100, 0), (77, 0), (75, 1), (52, 1), (50, 2), (27, 2), (25, 3), (12, 3), (10, 4), (1, 4)] {
        s.rig(|g| g.ship_mut(0).hp = full * f64::from(percent) / 100.0);
        s.steps(4);
        assert_eq!(foe(&s).damage, stage, "{percent}%");
    }
}

#[test]
fn shows_which_way_a_visible_ship_turns_and_for_how_long() {
    let s = Server::new();
    s.battle(&starter(), &starter());
    let steering = || match s.sight(BOB).foe {
        Foe::Visible(f) => (f.steer_dir, (f.steer_time * 120.0).round()),
        other => panic!("{other:?}"),
    };
    s.hold(ANN, TURNING, 8);
    s.steps(4);
    assert_eq!(steering(), (-1, 4.0));
    s.steps(4);
    assert_eq!(steering(), (-1, 8.0));
    s.hold(ANN, 0, 4);
    s.steps(4);
    assert_eq!(steering().0, 0);
}

#[test]
fn hides_a_cloaked_ship_except_while_it_flickers() {
    let s = Server::new();
    s.battle(&ship(0, 0, &[W1, A1]), &starter());
    s.hold(ANN, ABILITY, 4);
    s.steps(4);
    let (mut cloaked, mut flickers) = (0, 0);
    for _ in 0..40 {
        let seen = s.sight(BOB);
        match seen.foe {
            Foe::Cloaked => cloaked += 1,
            Foe::Flicker { .. } => flickers += 1,
            other => panic!("{other:?}"),
        }
        assert!(seen.events.iter().all(|e| e.side != 0 || e.place.is_none()));
        s.steps(4);
    }
    assert!(cloaked > 0 && flickers > 0);
}

#[test]
fn ends_the_fight_and_clears_it_when_a_player_stays_away() {
    let s = Server::new();
    s.battle(&starter(), &starter());
    s.steps(40);
    s.call(BOB, disconnect).unwrap();
    s.steps(40);
    assert_eq!(s.room(ANN).phase, Phase::Fight);
    s.wait(30 * SECOND);
    s.fire_away_timers();
    let r = s.room(ANN);
    assert_eq!((r.phase, r.winner, r.ending), (Phase::Over, Some(0), Some(Ending::Disconnected)));
    s.no_fight_left();
}

#[test]
fn saves_the_fight_once_per_second_and_drops_the_keys_it_covers() {
    let s = Server::new();
    s.battle(&starter(), &starter());
    let mut saves = std::collections::BTreeSet::new();
    for _ in 0..120 {
        s.hold(ANN, THRUSTING, 4);
        s.steps(4);
        saves.insert(s.saved().step);
        assert!(s.fight().step - s.saved().step < 120);
        assert!(s.0.db.pilot_input().count() < 31);
    }
    assert_eq!(saves.into_iter().collect::<Vec<_>>(), [0, 120, 240, 360, 480]);
}

/// What the owner does with SQL.
fn set_rate(s: &Server, updates: u32) {
    s.system(|c| {
        c.db.server_setting().id().delete(0);
        c.db.server_setting().insert(ServerSetting { id: 0, updates });
        Ok(())
    })
    .unwrap();
}
fn told_rate(s: &Server) -> u32 {
    server_info(&s.0.anonymous_view_context())[0].updates
}
fn timer(s: &Server) -> ScheduleAt {
    s.0.db.fight_timer().iter().next().expect("a timer").scheduled_at
}

#[test]
fn updates_30_times_a_second_unless_the_owner_chose_another_rate() {
    let every = |micros| ScheduleAt::Interval(TimeDuration::from_micros(micros));
    for (chosen, told, micros) in [(None, 30, 33_333), (Some(60), 60, 16_666), (Some(120), 120, 8_333), (Some(0), 10, 100_000), (Some(9999), 120, 8_333)] {
        let s = Server::new();
        if let Some(updates) = chosen {
            set_rate(&s, updates);
        }
        s.battle(&starter(), &starter());
        assert_eq!((told_rate(&s), timer(&s)), (told, every(micros)), "{chosen:?}");
    }
}

#[test]
fn plays_on_as_soon_as_keys_arrive_only_at_a_higher_rate() {
    for (updates, played) in [(30, 0), (120, 6)] {
        let s = Server::new();
        set_rate(&s, updates);
        s.battle(&starter(), &starter());
        // Six steps are due, but the timer has not come yet.
        s.0.clock.set(s.fight().clock_at + TimeDuration::from_micros(50_001));
        s.send(ANN, 2, &[TURNING; 20]).unwrap();
        assert_eq!(s.fight().step, played, "{updates}");
        s.send(BOB, 8, &[TURNING]).unwrap();
        assert_eq!(s.fight().step, played, "nothing more is due");
        s.tick();
        assert_eq!((s.fight().step, s.fight().held[0].keys), (6, TURNING));
    }
}

#[test]
fn has_room_for_keys_sent_one_step_at_a_time() {
    let s = Server::new();
    set_rate(&s, 120);
    s.battle(&starter(), &starter());
    for step in 0..360 {
        s.send(ANN, step + 170, &[TURNING]).unwrap();
        s.send(BOB, step + 170, &[THRUSTING]).unwrap();
        s.steps(1);
    }
    assert_eq!(s.fight().held, [Held { keys: TURNING, missed: 0 }, Held { keys: THRUSTING, missed: 0 }]);
}

#[test]
fn lets_the_fight_go_on_after_a_failed_check() {
    let s = Server::new();
    s.battle(&starter(), &starter());
    s.steps(8);
    s.rig(|g| g.ship_mut(0).energy = -1e6);
    s.steps(20);
    assert_eq!(s.fight().step, 28);
}

#[test]
fn ends_a_match_whose_saved_fight_cannot_be_read() {
    let s = Server::new();
    s.battle(&starter(), &starter());
    s.steps(8);
    let row = s.saved();
    s.system(|c| {
        c.db.checkpoint().room().update(Checkpoint { game: vec![1, 2, 3], ..row });
        Ok(())
    })
    .unwrap();
    forget_fights();
    s.steps(4);
    assert_eq!((s.room(ANN).phase, s.room(ANN).winner), (Phase::Over, None));
    s.no_fight_left();
}

#[test]
fn keeps_reports_and_logs_within_limits() {
    let s = Server::new();
    let report = |p, text: &str| s.call(p, |c| send_report(c, ReportKind::Bug, text.into(), "browser".into(), "1".into()));
    let log = |p, text: String| s.call(p, |c| send_debug_log(c, "browser".into(), "1".into(), text));
    assert!(report(ANN, " \n ").is_err());
    assert!(report(ANN, &"\u{e9}".repeat(1001)).is_err());
    report(ANN, " A\u{1b}[2J\nB ").unwrap();
    assert_eq!(s.0.db.report().iter().next().unwrap().text, "A[2J\nB");
    for _ in 1..5 {
        report(ANN, &"\u{e9}".repeat(1000)).unwrap();
    }
    assert!(report(ANN, "one more").is_err());
    report(BOB, "another player").unwrap();
    for bad in [String::new(), "x".repeat(64 * 1024 + 1), "\u{1b}[2J".into()] {
        assert!(log(ANN, bad).is_err());
    }
    for _ in 0..20 {
        log(ANN, "x".repeat(64 * 1024)).unwrap();
    }
    assert!(log(ANN, "x".into()).is_err());
    assert_eq!((s.0.db.report().count(), s.0.db.debug_log().count()), (6, 20));
    // Players cannot call what the server calls when a row's time has come.
    let row = s.0.db.sender().iter().next().unwrap();
    assert!(s.call(ANN, |c| crate::reports::forget_sender(c, row)).is_err());
}
#[test]
fn limits_what_all_players_send_together() {
    let s = Server::new();
    let send = |n: u128| {
        let payload = format!(r#"{{"iss":"test","sub":"crowd{n}"}}"#);
        let auth = TestAuth::from_jwt_payload(payload, ConnectionId::from_u128(n)).unwrap();
        s.0.with_reducer_tx(auth, |c| send_report(c, ReportKind::Suggestion, "more ships".into(), "browser".into(), "1".into()))
    };
    for n in 10..70 {
        send(n).unwrap();
    }
    assert!(send(100).is_err());
}
