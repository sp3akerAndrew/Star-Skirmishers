//! Turns off the parts of Bevy that this game does not use.
//!
//! Bevy runs over 200 systems for every picture, most of them for 3D, sprites and other things that the game does not
//! have. Each one costs a little even if it finds nothing to do. Whole plugins are left out in `plugins`. Bevy's
//! remaining plugins cannot be split, so `Trim` takes single systems out of the schedules by their names.
//!
//! To use one of these parts later, delete its line here. A name that a newer Bevy no longer has does no harm.
use bevy::app::{PluginGroupBuilder, TerminalCtrlCHandlerPlugin};
use bevy::diagnostic::DiagnosticsPlugin;
use bevy::ecs::message::{MessageRegistry, ShouldUpdateMessages};
use bevy::ecs::schedule::{InternedScheduleLabel, ScheduleCleanupPolicy, ScheduleLabel, Schedules};
use bevy::prelude::*;
use bevy::render::{MainWorld, RenderApp, RenderStartup};
use bevy::sprite_render::{ColorMaterialPlugin, Materials2dPlugin, Mesh2dRenderPlugin, SpriteRenderPlugin};

/// Systems whose name contains one of these do not run.
const UNUSED: &[&str] = &[
    // 3D and its effects.
    "bevy_core_pipeline::core_3d",
    "bevy_core_pipeline::deferred",
    "bevy_core_pipeline::mip_generation",
    "bevy_core_pipeline::oit",
    "bevy_core_pipeline::prepass",
    "bevy_core_pipeline::skybox",
    "components::Camera3d",
    "Transparent3d",
    "mark_3d_meshes",
    "occlusion_culling::OcclusionCulling",
    "visibility::range",
    "check_visibility_gpu_culling",
    "SkinnedMesh",
    "update_skinned_mesh_bounds",
    // The colors are already those of the screen, see `show.rs`.
    "tonemapping::node::tonemapping",
    "prepare_view_tonemapping_pipelines",
    "check_tonemapping_none",
    // The game is one mesh with transparent parts, which is always visible.
    "main_opaque_pass_2d",
    "core_2d::Opaque2d",
    "core_2d::AlphaMask2d",
    "visibility::calculate_bounds",
    "visibility::update_frusta",
    // Work that the graphics card can take over in large 3D scenes, and reading its results back.
    "batching::gpu_preprocessing",
    "sparse_buffer_vec",
    "gpu_readback",
    "storage::",
    "wireframe_specializations",
    // Kinds of files that the game does not have.
    "Assets<()>",
    "LoadedUntypedAsset",
    "LoadedFolder",
    "TextureAtlasLayout",
    "publish_asset_server_diagnostics",
    // The game reads the messages about keys, the mouse and touches itself, and has clocks of its own.
    "bevy_input::",
    "check_keyboard_focus_lost",
    "bevy_time::fixed",
    "check_delayed_command_queues",
    "globals::extract_time",
    #[cfg(not(feature = "measure"))]
    "window::screenshot",
];

/// Bevy's plugins without those for sprites, tile maps, moving objects and statistics.
pub fn plugins(all: impl PluginGroup) -> PluginGroupBuilder {
    all.build()
        .disable::<TerminalCtrlCHandlerPlugin>()
        .disable::<DiagnosticsPlugin>()
        .disable::<TransformPlugin>()
        .disable::<bevy::sprite::SpritePlugin>()
        // It would also add sprites and tile maps to these three.
        .disable::<SpriteRenderPlugin>()
        .add(Mesh2dRenderPlugin)
        .add(Materials2dPlugin)
        .add(ColorMaterialPlugin)
}

/// Builds for measuring can also run with all of Bevy, to compare.
pub fn on() -> bool {
    !(cfg!(feature = "measure") && std::env::var_os("NO_TRIM").is_some())
}

pub struct Trim;
impl Plugin for Trim {
    fn build(&self, _: &mut App) {}
    /// Runs after the other plugins have added their systems, and before Bevy moves the drawing to a thread.
    fn finish(&self, app: &mut App) {
        // Without the fixed steps, nothing would tell Bevy to forget old messages.
        app.world_mut().resource_mut::<MessageRegistry>().should_update = ShouldUpdateMessages::Always;
        trim(app.world_mut());
        // The systems that copy data for the drawing expect to find the world of the game inside their own.
        let mut main = MainWorld::default();
        std::mem::swap(&mut *main, app.world_mut());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            let world = render.world_mut();
            world.insert_resource(main);
            trim(world);
            main = world.remove_resource().unwrap_or_default();
        }
        std::mem::swap(&mut *main, app.world_mut());
    }
}
fn trim(world: &mut World) {
    let labels: Vec<InternedScheduleLabel> = world.resource::<Schedules>().iter().map(|(_, schedule)| schedule.label()).collect();
    for label in labels {
        // What runs only once costs nothing later, and others may need what it sets up.
        if label == RenderStartup.intern() {
            continue;
        }
        world.schedule_scope(label, |world, schedule| {
            let mut unused = Vec::new();
            for (_, system, _) in schedule.graph().systems.iter() {
                let name = system.name().to_string();
                if UNUSED.iter().any(|u| name.contains(u)) {
                    unused.push((name, system.default_system_sets()));
                }
            }
            for (name, sets) in unused {
                for set in sets {
                    // Others may have removed it with the same set before.
                    if let Err(e) = schedule.remove_systems_in_set(set, world, ScheduleCleanupPolicy::RemoveSystemsOnly) {
                        debug!("{name} stays: {e}");
                    }
                }
            }
        });
    }
}
