//! Star Skirmishers for the browser, without Bevy. The browser says when to draw the next picture, and between two
//! pictures the input waits in a list.
mod gpu;
mod paint;

use game::app::{Screen, Ui};
use game::canvas::{from_window, points_per_pixel, WIDTH};
use gpu::Gpu;
use paint::Paint;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use web_sys::{console, Event, HtmlCanvasElement, KeyboardEvent, MouseEvent, PointerEvent, Window};

enum Input {
    /// `at` is when the key moved, in milliseconds since the page was opened.
    Key { code: String, down: bool, repeat: bool, at: f64 },
    Pointer { place: (f64, f64), click: bool },
    /// A button of the mouse, by the numbers of the browser.
    Mouse { button: u8, down: bool, at: f64 },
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

/// Finds out whether the computer keeps up. Late pictures also make the keys late.
#[derive(Default)]
struct Pace {
    /// The usual time between two pictures in milliseconds.
    gap: f64,
    pictures: u32,
}
impl Pace {
    fn too_slow(&mut self, gap: f64) -> bool {
        // A page in the background gets no pictures. That says nothing about the computer.
        if gap > 0.0 && gap < 500.0 {
            self.gap += (gap.min(100.0) - self.gap) / f64::from(self.pictures.min(60) + 1);
            self.pictures += 1;
        }
        self.pictures > 60 && self.gap > 21.0
    }
}

/// Gives the canvas as many pixels as the screen has in its place. A computer that is too slow for that, usually one
/// without a graphics card for the browser, gets the 1280x720 that the art is made for.
fn fit(window: &Window, target: &HtmlCanvasElement, slow: bool) {
    let most = f64::from(target.client_width()).max(1.0);
    let ratio = if slow { window.device_pixel_ratio().min(WIDTH / most) } else { window.device_pixel_ratio() };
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
            // Writing a report. Only Escape is for the game then.
            let writing = e.target().is_some_and(|t| t.has_type::<web_sys::HtmlTextAreaElement>());
            if writing && code != "Escape" {
                return;
            }
            // Shortcuts of the browser keep working, but not in a fight, where Control may be the key of a weapon.
            let fighting = ui.try_borrow().is_ok_and(|ui| ui.screen == Screen::Fight);
            let function = code.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
            if !function && (fighting || !(e.ctrl_key() || e.meta_key() || e.alt_key())) {
                e.prevent_default();
            }
            input.borrow_mut().push(Input::Key { code, down, repeat: e.repeat(), at: e.time_stamp() });
        })?;
    }
    for (kind, down) in [("pointermove", false), ("pointerdown", true)] {
        let input = input.clone();
        on(&target, kind, move |e: PointerEvent| {
            let place = (f64::from(e.offset_x()), f64::from(e.offset_y()));
            // Fingers and pens click here. The mouse has events of its own below.
            input.borrow_mut().push(Input::Pointer { place, click: down && e.button() == 0 && e.pointer_type() != "mouse" });
        })?;
    }
    // Pointer events leave out a second button that is pressed while the first is held.
    let buttons = input.clone();
    on(&target, "mousedown", move |e: MouseEvent| {
        if let Ok(button) = u8::try_from(e.button()) {
            if button > 0 {
                e.prevent_default();
            }
            buttons.borrow_mut().push(Input::Mouse { button, down: true, at: e.time_stamp() });
        }
    })?;
    let buttons = input.clone();
    on(&window, "mouseup", move |e: MouseEvent| {
        if let Ok(button) = u8::try_from(e.button()) {
            // The side buttons would leave the page.
            if button > 2 {
                e.prevent_default();
            }
            buttons.borrow_mut().push(Input::Mouse { button, down: false, at: e.time_stamp() });
        }
    })?;
    on(&target, "auxclick", |e: Event| e.prevent_default())?;
    let lost = input.clone();
    on(&window, "blur", move |_: Event| lost.borrow_mut().push(Input::LostFocus))?;
    on(&target, "contextmenu", |e: Event| e.prevent_default())?;

    // The browser may take the graphics card away, for example when the computer sleeps.
    let first = Gpu::new(&target, &ui.borrow().c)?;
    let mut paint = if first.is_none() { Some(Paint::new(&target)?) } else { None };
    ui.borrow_mut().graphics_chip = paint.is_none();
    ui.borrow_mut().direct = first.as_ref().is_some_and(|g| g.direct);
    let slow = Rc::new(Cell::new(paint.is_some()));
    let gpu = Rc::new(RefCell::new(first));
    fit(&window, &target, slow.get());
    let (w, t, s) = (window.clone(), target.clone(), slow.clone());
    on(&window, "resize", move |_: Event| fit(&w, &t, s.get()))?;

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
    let (mut last, mut hand, mut pace) = (None, false, Pace::default());
    let frame = move |now: f64| {
        #[cfg(feature = "measure")]
        game::measure::lap_on(0, game::measure::Step::Between, true);
        if let Some(call) = again.borrow().as_ref() {
            let _ = page.request_animation_frame(call.as_ref().unchecked_ref());
        }
        let mut ui = ui.borrow_mut();
        let began = game::platform::now() * 1000.0;
        let zoom = ui.zoom();
        for event in input.take() {
            match event {
                Input::Key { code, down, repeat, at } => {
                    ui.key_late = game::platform::now() * 1000.0 - at;
                    if down { ui.key_down(&code, repeat) } else { ui.key_up(&code) }
                }
                Input::Pointer { place, click } => {
                    ui.mouse = from_window(place, (target.client_width().into(), target.client_height().into()), zoom);
                    if click {
                        ui.click();
                    }
                }
                Input::Mouse { button, down, at } => {
                    ui.key_late = game::platform::now() * 1000.0 - at;
                    if down { ui.mouse_down(button) } else { ui.mouse_up(button) }
                }
                Input::LostFocus => ui.lost_focus(),
            }
        }
        #[cfg(feature = "measure")]
        game::measure::lap(game::measure::Step::Input);
        let gap = now - last.replace(now).unwrap_or(now);
        if !slow.get() && pace.too_slow(gap) {
            slow.set(true);
            fit(&page, &target, true);
        }
        let size = (target.width().into(), target.height().into());
        ui.c.grain = points_per_pixel(size, zoom);
        let seconds = gap / 1000.0;
        ui.frame(seconds);
        if restored.take() {
            match Gpu::new(&target, &ui.c) {
                Ok(new) => drop(gpu.replace(new)),
                Err(e) => console::error_1(&e),
            }
        }
        if let Some(gpu) = gpu.borrow_mut().as_mut() {
            gpu.upload(&ui.c);
            #[cfg(feature = "measure")]
            game::measure::lap(game::measure::Step::Mesh);
            gpu.draw(&ui.c, &target, ui.zoom());
        }
        if let Some(Err(e)) = paint.as_mut().map(|p| p.draw(&ui.c, &target, ui.zoom())) {
            console::error_1(&e);
        }
        ui.picture_drawn(gap, began);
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
