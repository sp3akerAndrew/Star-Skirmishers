//! Times each step of a frame while the computer plays the same fights in every version of the game. Only builds with
//! `--features measure` contain this. `--bench=local` plays three whole fights, `--bench=online --code=ABCDE` joins a room.
use crate::app::{Mode, Screen, Ui};
use crate::platform;
use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::render::view::prepare_windows;
use bevy::render::{Render, RenderApp, RenderSystems};
use shared::combat::{Game, Options};
use shared::fleet::{build_cpu, Fleet, Seen};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Between two frames: waiting, the window system, and in a browser everything outside this program's callback.
    Between,
    BevyBefore,
    Input,
    Network,
    Simulation,
    Pilot,
    Effects,
    Picture,
    Mesh,
    BevyAfter,
    Extract,
    Commands,
    /// Uploading the mesh.
    Meshes,
    /// Deciding what to draw and in which order.
    Prepare,
    /// Waiting until the window has a free picture to draw on.
    Acquire,
    Buffers,
    /// Recording the commands, handing them to the graphics driver and presenting.
    Submit,
    Cleanup,
}
use Step::*;
const NAMES: [Step; 18] =
    [Between, BevyBefore, Input, Network, Simulation, Pilot, Effects, Picture, Mesh, BevyAfter, Extract, Commands, Meshes, Prepare, Acquire, Buffers, Submit, Cleanup];

/// With threads, drawing runs next to the game and has a clock of its own.
struct Clock {
    last: f64,
    now: [f32; NAMES.len()],
    frames: Vec<[f32; NAMES.len()]>,
}
static CLOCKS: [Mutex<Clock>; 2] = [const { Mutex::new(Clock { last: 0.0, now: [0.0; NAMES.len()], frames: Vec::new() }) }; 2];
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn lap_on(clock: usize, step: Step, end: bool) {
    let mut c = CLOCKS[clock].lock().unwrap();
    let t = platform::now() * 1000.0;
    c.now[step as usize] += (t - c.last) as f32;
    c.last = t;
    if end {
        let row = std::mem::take(&mut c.now);
        if ON.load(std::sync::atomic::Ordering::Relaxed) {
            c.frames.push(row);
        }
    }
}
/// The time since the last lap belongs to this step.
pub fn lap(step: Step) {
    lap_on(0, step, false);
}
fn draw_lap(step: Step) -> impl Fn() {
    move || lap_on(usize::from(cfg!(feature = "threads")), step, false)
}

#[derive(ScheduleLabel, Debug, Hash, PartialEq, Eq, Clone)]
struct Begin;
#[derive(ScheduleLabel, Debug, Hash, PartialEq, Eq, Clone)]
struct End;

pub fn install(app: &mut App) {
    app.init_schedule(Begin).init_schedule(End);
    app.add_systems(Begin, || lap_on(0, Between, true)).add_systems(End, || lap(BevyAfter));
    let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
    order.insert_before(First, Begin);
    order.insert_after(Last, End);
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.add_systems(
        Render,
        (
            // With threads this includes waiting for the game, so it counts as time between two pictures.
            (|| if cfg!(feature = "threads") { lap_on(1, Between, true) } else { lap(Extract) }).before(RenderSystems::ExtractCommands),
            draw_lap(Commands).after(RenderSystems::ExtractCommands).before(RenderSystems::PrepareAssets),
            draw_lap(Meshes).after(RenderSystems::PrepareMeshes).before(RenderSystems::CreateViews),
            draw_lap(Prepare).before(prepare_windows).after(RenderSystems::Specialize),
            draw_lap(Acquire).after(prepare_windows).before(RenderSystems::Queue),
            draw_lap(Prepare).after(RenderSystems::PhaseSort).before(RenderSystems::Prepare),
            draw_lap(Buffers).after(RenderSystems::Prepare).before(RenderSystems::Render),
            draw_lap(Submit).after(RenderSystems::Render).before(RenderSystems::Cleanup),
            draw_lap(Cleanup).after(RenderSystems::PostCleanup),
        ),
    );
}

#[derive(Default)]
pub struct Bench {
    pub on: bool,
    pub online: bool,
    /// Held down by the computer pilot in an online fight.
    pub keys: shared::combat::Keys,
    round: usize,
    steps: u32,
    results: Vec<String>,
    finished: bool,
}
/// Both factions, both plans of the computer's shipyard, and the seed of the world.
const FIGHTS: [([u8; 2], [usize; 2], u32); 3] = [([0, 1], [3, 7], 11), ([2, 3], [0, 9], 22), ([1, 2], [5, 2], 33)];

impl Ui {
    /// Runs before every frame.
    pub fn bench_frame(&mut self) {
        if !self.bench.on {
            match platform::option("bench").as_deref() {
                Some(kind) => (self.bench.on, self.bench.online) = (true, kind == "online"),
                None => return,
            }
        }
        if self.bench.finished || self.clock < 3.0 {
            return;
        }
        if self.bench.online {
            if self.bench_online() {
                self.bench_finish();
            }
        } else if self.screen != Screen::Fight {
            self.bench_round();
        }
        ON.store(self.screen == Screen::Fight, std::sync::atomic::Ordering::Relaxed);
    }
    fn bench_round(&mut self) {
        let Some((factions, styles, seed)) = FIGHTS.get(self.bench.round).copied() else { return self.bench_finish() };
        self.bench.round += 1;
        self.bench.steps = 0;
        (self.mode, self.solo, self.skill, self.faction) = (Mode::Standard, true, 1, factions);
        self.intel = Default::default();
        self.fleets = (0..2)
            .map(|i| {
                let mut f = Fleet::standard(factions[i]);
                f.cash = 2000;
                build_cpu(&mut f, styles[i], 3, Seen::default(), 1);
                f
            })
            .collect();
        self.open = [0, 1].map(|i| self.fleets[i].first().unwrap_or(0));
        let game = Game::new(&[&self.fleets[0], &self.fleets[1]], &self.open, seed, Options::default());
        self.show_game(game);
        self.particles.clear();
        self.go(Screen::Fight);
    }
    /// Sends in the next ships at once. Returns true if the fight goes on.
    pub fn bench_replace(&mut self, g: &mut Game) -> bool {
        self.bench.steps += 1;
        if g.done {
            let ships: Vec<String> = g.ships().map(|s| format!("{} {} {}", s.x, s.y, s.hp)).collect();
            self.bench.results.push(format!("{} steps, winner {:?}, {}", self.bench.steps, g.winner, ships.join(" / ")));
            // Any screen other than the fight starts the next round.
            self.screen = Screen::Results;
            return false;
        }
        for side in g.need.clone() {
            let next = g.reserves(side.into()).next().map(|s| s.slot);
            if let Some(slot) = next {
                g.replace(side, slot.into());
            }
        }
        true
    }
    fn bench_finish(&mut self) {
        self.bench.finished = true;
        ON.store(false, std::sync::atomic::Ordering::Relaxed);
        let names: Vec<String> = NAMES.iter().map(|n| format!("{n:?}")).collect();
        let [main, draw] = [0, 1].map(|i| std::mem::take(&mut CLOCKS[i].lock().unwrap().frames));
        let text = serde_json::json!({ "names": names, "results": self.bench.results, "main": main, "draw": draw }).to_string();
        platform::report(&text);
    }
}
