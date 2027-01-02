//! What differs between a browser and a desktop program: storage, settings, files and clocks.
#[cfg(target_arch = "wasm32")]
pub use web::*;
#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;

    fn window() -> web_sys::Window {
        web_sys::window().expect("the game runs in a page")
    }
    /// Seconds since the page was opened.
    pub fn now() -> f64 {
        window().performance().map_or(0.0, |p| p.now() / 1000.0)
    }
    pub fn seed() -> u64 {
        js_sys::Math::random().to_bits() ^ js_sys::Date::now().to_bits()
    }
    /// The browser with its main version, and the system. No more than that, because the log is anonymous.
    pub fn browser() -> (String, &'static str) {
        let agent = window().navigator().user_agent().unwrap_or_default();
        super::name_browser(&agent)
    }
    /// The JavaScript game is on the same web site. It keeps the same things in another form, so the names must differ.
    fn own(key: &str) -> String {
        format!("rust-{key}")
    }
    pub fn load(key: &str) -> Option<String> {
        window().local_storage().ok()??.get_item(&own(key)).ok()?
    }
    pub fn store(key: &str, value: &str) -> bool {
        window().local_storage().ok().flatten().is_some_and(|s| s.set_item(&own(key), value).is_ok())
    }
    /// Kept for this tab only, also when it reloads.
    pub fn load_tab(key: &str) -> Option<String> {
        window().session_storage().ok()??.get_item(&own(key)).ok()?
    }
    pub fn store_tab(key: &str, value: &str) {
        if let Ok(Some(s)) = window().session_storage() {
            let _ = s.set_item(&own(key), value);
        }
    }
    /// A setting from the address of the page, such as `?server=...`.
    pub fn option(name: &str) -> Option<String> {
        web_sys::UrlSearchParams::new_with_str(&window().location().search().ok()?).ok()?.get(name)
    }
    /// Whether the computer has a network at all, as far as the browser knows.
    pub fn online() -> bool {
        window().navigator().on_line()
    }
    /// A small request over the network, and how it went.
    pub struct Probe(Rc<Cell<Option<(bool, f64)>>>);
    impl Probe {
        /// Whether there was an answer, and when.
        pub fn answer(&self) -> Option<(bool, f64)> {
            self.0.get()
        }
    }
    /// Asks an address for nothing but an answer, or the page's own web site if there is none. Any answer will do.
    pub fn probe(address: Option<&str>) -> Probe {
        let result = Rc::new(Cell::new(None));
        let settings = web_sys::RequestInit::new();
        settings.set_method("HEAD");
        settings.set_mode(web_sys::RequestMode::NoCors);
        settings.set_cache(web_sys::RequestCache::NoStore);
        settings.set_credentials(web_sys::RequestCredentials::Omit);
        // Without what follows the question mark, which can name a server.
        let address = address.map_or_else(|| window().location().pathname().unwrap_or("/".into()), str::to_string);
        let (answer, done) = (window().fetch_with_str_and_init(&address, &settings), result.clone());
        wasm_bindgen_futures::spawn_local(async move {
            let ok = wasm_bindgen_futures::JsFuture::from(answer).await.is_ok();
            done.set(Some((ok, now())));
        });
        Probe(result)
    }
    /// Shows or hides the buttons for touch screens, which are part of the page.
    pub fn show_touch(on: bool) {
        if let Some(e) = window().document().and_then(|d| d.document_element()) {
            let _ = e.class_list().toggle_with_force("live", on);
        }
    }

    /// The page has a real text box for reports, so that phones show a keyboard and pasting works.
    fn text_box() -> Option<web_sys::HtmlTextAreaElement> {
        window().document()?.get_element_by_id("report")?.dyn_into().ok()
    }
    pub fn show_box(on: bool) {
        let Some(b) = text_box().filter(|b| b.hidden() == on) else { return };
        b.set_hidden(!on);
        if on {
            focus_box();
        } else if let Some(game) = window().document().and_then(|d| d.get_element_by_id("game")) {
            // Keys go to the game again.
            let _ = game.unchecked_into::<web_sys::HtmlElement>().focus();
        }
    }
    pub fn focus_box() {
        if let Some(b) = text_box() {
            let _ = b.focus();
        }
    }
    pub fn box_text() -> Option<String> {
        text_box().map(|b| b.value())
    }
    pub fn clear_box() {
        if let Some(b) = text_box() {
            b.set_value("");
        }
    }

    thread_local! {
        static TOUCHED: RefCell<Vec<(u8, bool)>> = const { RefCell::new(Vec::new()) };
        static INSPECT: RefCell<String> = const { RefCell::new(String::new()) };
        static WATCHED: Cell<bool> = const { Cell::new(false) };
    }
    /// The page calls this for its touch buttons.
    #[wasm_bindgen]
    pub fn touch_key(key: u8, down: bool) {
        TOUCHED.with_borrow_mut(|all| all.push((key, down)));
    }
    pub fn touched() -> Vec<(u8, bool)> {
        TOUCHED.take()
    }
    /// Tells tests what is going on, once one has asked.
    pub fn publish_state(text: impl FnOnce() -> String) {
        if WATCHED.get() {
            INSPECT.replace(text());
        }
    }
    #[cfg(feature = "measure")]
    pub fn report(text: &str) {
        let _ = js_sys::Reflect::set(&window(), &"MEASURED".into(), &text.into());
    }
    #[wasm_bindgen]
    pub fn game_state() -> String {
        WATCHED.set(true);
        INSPECT.with_borrow(Clone::clone)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use desktop::*;
#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    pub fn now() -> f64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64()
    }
    fn since_1970() -> std::time::Duration {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
    }
    pub fn seed() -> u64 {
        #[cfg(feature = "measure")]
        if std::env::var_os("STILLS").is_some() {
            return 1;
        }
        since_1970().as_nanos() as u64
    }
    pub fn browser() -> (String, &'static str) {
        ("none".into(), match std::env::consts::OS { "windows" => "Windows", "macos" => "macOS", "linux" => "Linux", "android" => "Android", "ios" => "iOS", _ => "other" })
    }
    fn file() -> Option<PathBuf> {
        // Tests must not touch the settings of the player.
        if cfg!(test) {
            return None;
        }
        let home = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?;
        Some(PathBuf::from(home).join("star-skirmishers.json"))
    }
    fn kept() -> &'static Mutex<BTreeMap<String, String>> {
        static KEPT: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new();
        KEPT.get_or_init(|| {
            let text = file().and_then(|f| std::fs::read_to_string(f).ok());
            Mutex::new(text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
        })
    }
    pub fn load(key: &str) -> Option<String> {
        kept().lock().ok()?.get(key).cloned()
    }
    pub fn store(key: &str, value: &str) -> bool {
        let Ok(mut kept) = kept().lock() else { return false };
        kept.insert(key.into(), value.into());
        match (file(), serde_json::to_string(&*kept)) {
            (Some(f), Ok(text)) => std::fs::write(f, text).is_ok(),
            _ => cfg!(test),
        }
    }
    /// Every program is a player of its own, so that two of them can play each other.
    pub fn load_tab(_key: &str) -> Option<String> {
        None
    }
    pub fn store_tab(_key: &str, _value: &str) {}
    /// A setting from the command line, such as `--server=...`.
    pub fn option(name: &str) -> Option<String> {
        std::env::args().find_map(|a| a.strip_prefix("--")?.strip_prefix(name)?.strip_prefix('=').map(str::to_string))
    }
    pub fn save_file(name: &str, text: &str) {
        let _ = std::fs::write(name, text);
    }
    pub fn online() -> bool {
        true
    }
    /// Only the browser client looks for the cause of a stall.
    pub struct Probe;
    impl Probe {
        pub fn answer(&self) -> Option<(bool, f64)> {
            None
        }
    }
    pub fn probe(_address: Option<&str>) -> Probe {
        Probe
    }
    pub fn show_touch(_on: bool) {}
    /// The program draws its own text box.
    pub fn show_box(_on: bool) {}
    pub fn focus_box() {}
    pub fn clear_box() {}
    pub fn box_text() -> Option<String> {
        None
    }
    pub fn touched() -> Vec<(u8, bool)> {
        Vec::new()
    }
    #[cfg(feature = "measure")]
    pub fn report(text: &str) {
        save_file(&option("out").unwrap_or("measured.json".into()), text);
        std::process::exit(0);
    }
    pub fn publish_state(_text: impl FnOnce() -> String) {}
}

/// The name and main version of a browser, and its system, from what it calls itself.
#[cfg(any(test, target_arch = "wasm32"))]
fn name_browser(agent: &str) -> (String, &'static str) {
    // Most browsers also claim to be Chrome or Safari, so those come last.
    let names = [("Edg", "Edge"), ("OPR", "Opera"), ("SamsungBrowser", "Samsung"), ("Firefox", "Firefox"), ("FxiOS", "Firefox"), ("CriOS", "Chrome"), ("Chrome", "Chrome"), ("Version", "Safari")];
    let find = |mark: &str| {
        let rest = agent.split_once(&format!("{mark}/"))?.1;
        Some(rest.chars().take_while(char::is_ascii_digit).take(4).collect::<String>())
    };
    let browser = names.iter().find_map(|(mark, name)| Some(format!("{name} {}", find(mark)?))).unwrap_or("other".into());
    // Android also says Linux, and phones from Apple also say Mac.
    let systems = [("Android", "Android"), ("iPhone", "iOS"), ("iPad", "iOS"), ("Windows", "Windows"), ("CrOS", "ChromeOS"), ("Mac OS", "macOS"), ("Linux", "Linux")];
    (browser, systems.iter().find(|s| agent.contains(s.0)).map_or("other", |s| s.1))
}
#[cfg(test)]
#[test]
fn names_browsers() {
    let on = |t: &str| name_browser(t);
    assert_eq!(on("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36"), ("Chrome 143".into(), "Windows"));
    assert_eq!(on("Mozilla/5.0 (Windows NT 10.0) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0"), ("Edge 143".into(), "Windows"));
    assert_eq!(on("Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) Version/19.0 Mobile/15E148 Safari/604.1"), ("Safari 19".into(), "iOS"));
    assert_eq!(on("Mozilla/5.0 (Android 16; Mobile; rv:140.0) Gecko/140.0 Firefox/140.0"), ("Firefox 140".into(), "Android"));
    assert_eq!(on("something else"), ("other".into(), "other"));
}

/// A random number from 0 to 1, for things that do not matter to the rules.
pub fn random() -> f64 {
    use std::cell::Cell;
    thread_local!(static STATE: Cell<u64> = Cell::new(seed() | 1));
    STATE.with(|s| {
        let mut x = s.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    })
}
