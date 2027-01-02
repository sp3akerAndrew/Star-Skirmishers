//! Star Skirmishers in Bevy. Bevy provides the window, the input and the graphics card. The game draws every picture anew,
//! like the original did on its canvas.
#[cfg(feature = "measure")]
mod measure;
#[cfg(feature = "profile")]
mod profile;
mod show;
mod trim;

use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseButtonInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::render::settings::{Backends, WgpuSettings};
use bevy::render::RenderPlugin;
use bevy::window::{CursorIcon, PresentMode, PrimaryWindow, SystemCursorIcon, WindowFocused, WindowResolution};
use bevy::winit::WinitSettings;
use game::app::Ui;
use game::canvas::from_window;

fn main() {
    let window = Window {
        title: "Star Skirmishers".into(),
        resolution: WindowResolution::new(1280, 720),
        present_mode: if cfg!(feature = "measure") && std::env::var_os("NO_VSYNC").is_some() { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: true,
        ..default()
    };
    let mut graphics = WgpuSettings::default();
    // Some older Vulkan drivers show only a white window. WGPU_BACKEND still chooses another way to draw.
    if cfg!(windows) && Backends::from_env().is_none() {
        graphics.backends = Some(Backends::DX12);
    }
    let plugins = DefaultPlugins
        .set(WindowPlugin { primary_window: Some(window), ..default() })
        .set(RenderPlugin { render_creation: graphics.into(), ..default() });
    #[cfg(feature = "profile")]
    let plugins = plugins.set(bevy::log::LogPlugin { custom_layer: |_| Some(Box::new(profile::Profile)), ..default() });
    let mut app = App::new();
    if trim::on() {
        app.add_plugins(trim::plugins(plugins)).add_plugins(trim::Trim);
    } else {
        app.add_plugins(plugins);
    }
    #[cfg(feature = "measure")]
    measure::install(&mut app);
    app
        .insert_resource(ClearColor(Color::srgb_u8(1, 2, 8)))
        // An online fight goes on while another window is in front.
        .insert_resource(WinitSettings::continuous())
        .insert_non_send(Ui::new())
        .add_systems(Startup, start)
        .add_systems(Update, (input, picture).chain())
        .run();
}

fn start(
    ui: NonSend<Ui>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    show::set_up(&ui.c, &mut commands, &mut meshes, &mut materials, &mut images);
}

/// The name of a key as browsers write it, which is also how the bindings are saved.
fn code(key: KeyCode) -> String {
    format!("{key:?}")
}

fn input(
    mut ui: NonSendMut<Ui>,
    mut keys: MessageReader<KeyboardInput>,
    mut buttons: MessageReader<MouseButtonInput>,
    mut touches: MessageReader<TouchInput>,
    mut focus: MessageReader<WindowFocused>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    #[cfg(feature = "measure")]
    game::measure::lap(game::measure::Step::BevyBefore);
    let size = (window.width().into(), window.height().into());
    let zoom = ui.zoom();
    if let Some(p) = window.cursor_position() {
        ui.mouse = from_window((p.x.into(), p.y.into()), size, zoom);
    }
    for key in keys.read() {
        let name = code(key.key_code);
        match key.state {
            ButtonState::Pressed => {
                ui.key_down(&name, key.repeat);
                if let Some(text) = &key.text {
                    ui.type_text(text);
                }
            }
            ButtonState::Released => ui.key_up(&name),
        }
    }
    for b in buttons.read() {
        // The numbers that browsers use.
        let button = match b.button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            MouseButton::Back => 3,
            MouseButton::Forward => 4,
            MouseButton::Other(_) => continue,
        };
        if b.state == ButtonState::Pressed { ui.mouse_down(button) } else { ui.mouse_up(button) }
    }
    for t in touches.read() {
        if t.phase == bevy::input::touch::TouchPhase::Started {
            ui.mouse = from_window((t.position.x.into(), t.position.y.into()), size, zoom);
            ui.click();
        }
    }
    if focus.read().any(|f| !f.focused) {
        ui.lost_focus();
    }
    #[cfg(feature = "measure")]
    game::measure::lap(game::measure::Step::Input);
}

fn picture(
    mut ui: NonSendMut<Ui>,
    time: Res<Time<Real>>,
    screen: Res<show::Screen>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut view: Single<&mut Projection, With<Camera2d>>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut commands: Commands,
    mut shown: Local<(f64, bool)>,
) {
    let began = game::platform::now() * 1000.0;
    #[cfg(feature = "measure")]
    let sec = measure::still(&mut commands).unwrap_or(time.delta_secs_f64());
    #[cfg(not(feature = "measure"))]
    let sec = time.delta_secs_f64();
    ui.frame(sec);
    show::show(&ui.c, &screen, &mut meshes);
    ui.picture_drawn(time.delta_secs_f64() * 1000.0, began);
    let now = (ui.zoom(), ui.over_target());
    if now.0 != shown.0 {
        **view = show::projection(now.0);
    }
    if now.1 != shown.1 {
        commands.entity(*window).insert(CursorIcon::from(if now.1 { SystemCursorIcon::Pointer } else { SystemCursorIcon::Default }));
    }
    *shown = now;
    #[cfg(feature = "measure")]
    game::measure::lap(game::measure::Step::Mesh);
}
