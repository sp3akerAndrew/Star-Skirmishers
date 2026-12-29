//! Star Skirmishers for the browser, without Bevy. The browser says when to draw the next picture, and between two
//! pictures the input waits in a list.
mod gpu;

use game::app::{Screen, Ui};
use game::canvas::from_window;
use gpu::Gpu;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{console, Event, HtmlCanvasElement, KeyboardEvent, PointerEvent, Window};

enum Input {
    Key { code: String, down: bool, repeat: bool },
    Pointer { place: (f64, f64), click: bool },
    LostFocus,
}

struct Console;
impl log::Log for Console {
    fn enabled(&self, about: &log::Metadata) -> bool {
        about.level() <= log::Level::Info
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let text = JsValue::from(record.args().to_string());
            match record.level() {
                log::Level::Error => console::error_1(&text),
                log::Level::Warn => console::warn_1(&text),
                _ => console::log_1(&text),
            }
        }
    }
    fn flush(&self) {}
}

/// Calls `act` for every event of this kind, as long as the page is open.
fn on<E: JsCast + 'static>(target: &web_sys::EventTarget, kind: &str, act: impl FnMut(E) + 'static) -> Result<(), JsValue> {
    let mut act = act;
    let call = Closure::<dyn FnMut(Event)>::new(move |e: Event| act(e.unchecked_into()));
    target.add_event_listener_with_callback(kind, call.into_js_value().unchecked_ref())
}

/// Gives the canvas as many pixels as the screen has in its place.
fn fit(window: &Window, target: &HtmlCanvasElement) {
    let ratio = window.device_pixel_ratio();
    let pixels = |points: i32| (f64::from(points) * ratio).round().max(1.0) as u32;
    let (w, h) = (pixels(target.client_width()), pixels(target.client_height()));
    // Setting the size also clears the canvas.
    if (target.width(), target.height()) != (w, h) {
        target.set_width(w);
        target.set_height(h);
    }
}

fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("the game needs a page")?;
    let target: HtmlCanvasElement = window.document().and_then(|d| d.get_element_by_id("game")).ok_or("the page has no canvas")?.unchecked_into();
    let ui = Rc::new(RefCell::new(Ui::new()));
    let input = Rc::new(RefCell::new(Vec::new()));

    for (kind, down) in [("keydown", true), ("keyup", false)] {
        let (ui, input) = (ui.clone(), input.clone());
        on(&window, kind, move |e: KeyboardEvent| {
            let code = e.code();
            // Shortcuts of the browser keep working, but not in a fight, where Control may be the key of a weapon.
            let fighting = ui.try_borrow().is_ok_and(|ui| ui.screen == Screen::Fight);
            let function = code.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
            if !function && (fighting || !(e.ctrl_key() || e.meta_key() || e.alt_key())) {
                e.prevent_default();
            }
            input.borrow_mut().push(Input::Key { code, down, repeat: e.repeat() });
        })?;
    }
    for (kind, down) in [("pointermove", false), ("pointerdown", true)] {
        let input = input.clone();
        on(&target, kind, move |e: PointerEvent| {
            let place = (f64::from(e.offset_x()), f64::from(e.offset_y()));
            input.borrow_mut().push(Input::Pointer { place, click: down && e.button() == 0 });
        })?;
    }
    let lost = input.clone();
    on(&window, "blur", move |_: Event| lost.borrow_mut().push(Input::LostFocus))?;
    on(&target, "contextmenu", |e: Event| e.prevent_default())?;
    fit(&window, &target);
    let (w, t) = (window.clone(), target.clone());
    on(&window, "resize", move |_: Event| fit(&w, &t))?;

    // The browser may take the graphics card away, for example when the computer sleeps.
    let gpu = Rc::new(RefCell::new(Some(Gpu::new(&target, &ui.borrow().c)?)));
    let gone = gpu.clone();
    on(&target, "webglcontextlost", move |e: Event| {
        // Without this the browser would never give it back.
        e.prevent_default();
        gone.replace(None);
    })?;
    let restored = Rc::new(Cell::new(false));
    let back = restored.clone();
    on(&target, "webglcontextrestored", move |_: Event| back.set(true))?;

    let next: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::default();
    let again = next.clone();
    let page = window.clone();
    let (mut last, mut hand) = (None, false);
    let frame = move |now: f64| {
        #[cfg(feature = "measure")]
        game::measure::lap_on(0, game::measure::Step::Between, true);
        if let Some(call) = again.borrow().as_ref() {
            let _ = page.request_animation_frame(call.as_ref().unchecked_ref());
        }
        let mut ui = ui.borrow_mut();
        let zoom = ui.zoom();
        for event in input.take() {
            match event {
                Input::Key { code, down: true, repeat } => ui.key_down(&code, repeat),
                Input::Key { code, .. } => ui.key_up(&code),
                Input::Pointer { place, click } => {
                    ui.mouse = from_window(place, (target.client_width().into(), target.client_height().into()), zoom);
                    if click {
                        ui.click();
                    }
                }
                Input::LostFocus => ui.lost_focus(),
            }
        }
        #[cfg(feature = "measure")]
        game::measure::lap(game::measure::Step::Input);
        let seconds = (now - last.replace(now).unwrap_or(now)) / 1000.0;
        ui.frame(seconds.clamp(0.0, 0.1));
        if restored.take() {
            match Gpu::new(&target, &ui.c) {
                Ok(new) => drop(gpu.replace(Some(new))),
                Err(e) => console::error_1(&e),
            }
        }
        if let Some(gpu) = gpu.borrow_mut().as_mut() {
            gpu.upload(&ui.c);
            #[cfg(feature = "measure")]
            game::measure::lap(game::measure::Step::Mesh);
            gpu.draw(&ui.c, &target, ui.zoom());
        }
        let over = ui.over_target();
        if over != hand {
            hand = over;
            let _ = target.style().set_property("cursor", if over { "pointer" } else { "default" });
        }
        #[cfg(feature = "measure")]
        game::measure::lap(game::measure::Step::Submit);
    };
    next.replace(Some(Closure::new(frame)));
    window.request_animation_frame(next.borrow().as_ref().ok_or("no frame")?.as_ref().unchecked_ref())?;
    // The frame holds its own handle, so it lives as long as the page.
    Ok(())
}

fn main() {
    std::panic::set_hook(Box::new(|info| console::error_1(&info.to_string().into())));
    let _ = log::set_logger(&Console);
    log::set_max_level(log::LevelFilter::Info);
    if let Err(e) = start() {
        wasm_bindgen::throw_val(e);
    }
}
