//! Tells the clocks of `game::measure` which parts of Bevy have finished. Only builds with `--features measure` contain this.
use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy::render::view::prepare_windows;
use bevy::render::{Render, RenderApp, RenderSystems};
use game::measure::Step::{self, *};
use game::measure::{lap, lap_on};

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

/// With STILLS=folder, the time between two pictures is always the same, and some pictures become files. Two builds should
/// then make the same files.
pub fn still(commands: &mut bevy::prelude::Commands) -> Option<f64> {
    use bevy::render::view::window::screenshot::{save_to_disk, Screenshot};
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let folder = std::env::var("STILLS").ok()?;
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if n % 150 == 100 {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{folder}/{n:05}.png")));
    }
    Some(1.0 / 60.0)
}
