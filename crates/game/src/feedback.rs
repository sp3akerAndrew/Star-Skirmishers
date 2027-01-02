//! Reports that players write, and the log of their fights, which is only kept and sent while they allow it. Neither says
//! who it is from: no names, no room code and no text that was typed elsewhere.
use crate::app::{Mode, Screen, Ui, ACTIONS};
use crate::canvas::{rgb, rgba};
use crate::draw::*;
use crate::net::{post, Message, Posted};
use crate::platform;
use serde_json::{json, Value};
use std::collections::VecDeque;

/// The server takes up to 64 KB. The rest is for what stands around the list.
const LOG_BYTES: usize = 62_000;
pub const REPORT_LETTERS: usize = 1000;
/// Seconds to wait for the server to take a report.
const PATIENCE: f64 = 15.0;
/// The place for the text of a report. In the browser, web/index.html puts a real text box there.
const FIELD: [f64; 4] = [190.0, 268.0, 900.0, 236.0];
const CLIENT: &str = if cfg!(target_arch = "wasm32") { "rust browser" } else { "rust desktop" };

fn version() -> String {
    format!("1.131 {:08x}", shared::VERSION)
}

/// What happened in the last fight, oldest first. The oldest rows make way when it gets too long.
#[derive(Default)]
pub struct Journal {
    pub on: bool,
    rows: VecDeque<String>,
    bytes: usize,
}
impl Journal {
    pub fn note(&mut self, kind: &str, details: Value) {
        if !self.on {
            return;
        }
        let mut row = vec![json!((platform::now() * 10000.0).round() / 10.0), json!(kind)];
        match details {
            Value::Array(all) => row.extend(all),
            one => row.push(one),
        }
        // The server only takes plain ASCII, so that no log can confuse the terminal that shows it.
        let row: String = Value::Array(row).to_string().chars().map(|c| if (' '..='~').contains(&c) { c } else { '?' }).collect();
        self.bytes += row.len() + 1;
        self.rows.push_back(row);
        while self.bytes > LOG_BYTES {
            self.bytes -= self.rows.pop_front().map_or(self.bytes, |r| r.len() + 1);
        }
    }
    fn clear(&mut self) {
        self.rows.clear();
        self.bytes = 0;
    }
    /// The whole log as JSON, which empties it.
    fn take(&mut self, about: &Value) -> String {
        let rows: Vec<String> = self.rows.drain(..).collect();
        self.bytes = 0;
        format!(r#"{{"about":{about},"rows":[{}]}}"#, rows.join(","))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Sending {
    #[default]
    Writing,
    Waiting(f64),
    Sent,
    Failed(String),
}
/// The pictures since a moment: how many there were, the longest gap in milliseconds, and how many gaps were over 25.
#[derive(Default)]
struct Pictures {
    since: f64,
    count: u32,
    worst: f64,
    slow: u32,
}
/// How often a time in milliseconds came up, in steps of one. This takes the same room for a long fight as for a short one.
#[derive(Default)]
struct Spread {
    counts: Vec<u32>,
    all: u32,
    /// Those that were too long to count with the others, and the longest of them.
    long: u32,
    longest: f64,
}
impl Spread {
    /// Longer times come from a hidden window, a sleeping computer or a stalled network.
    const MOST: usize = 1000;
    fn add(&mut self, ms: f64) {
        let ms = ms.max(0.0).round() as usize;
        if ms > Self::MOST {
            self.long += 1;
            self.longest = self.longest.max(ms as f64);
            return;
        }
        self.counts.resize(Self::MOST + 1, 0);
        self.counts[ms] += 1;
        self.all += 1;
    }
    /// The time that this share of all times does not exceed.
    fn at(&self, share: f64) -> usize {
        let mut left = (f64::from(self.all) * share).ceil().max(1.0) as u32;
        self.counts.iter().position(|n| { let found = *n >= left; left = left.saturating_sub(*n); found }).unwrap_or(0)
    }
    fn over(&self, ms: usize) -> u32 {
        self.counts.iter().skip(ms + 1).sum()
    }
    fn summary(&self) -> Value {
        if self.all + self.long == 0 {
            return Value::Null;
        }
        let mut all = json!({ "count": self.all, "usual": self.at(0.5), "slow": self.at(0.95), "worst": self.at(1.0) });
        // Apart from the rest, so that a hidden window does not spoil the other numbers.
        if self.long > 0 {
            (all["over 1000"], all["longest"]) = (json!(self.long), json!(self.longest));
        }
        all
    }
}
/// What helps to find out why a game felt slow.
#[derive(Default)]
struct Lag {
    pictures: Spread,
    keys: Spread,
    draw: Spread,
    connection: Spread,
    lost: u32,
    /// When the keys were pressed that no picture has shown yet.
    waiting: Vec<f64>,
}
impl Lag {
    /// The rate of the screen: the nearest usual one, if the pictures came about that often.
    fn screen_rate(&self) -> Option<u32> {
        if self.pictures.all < 60 {
            return None;
        }
        // The mean of the gaps near the usual one. Late pictures say nothing about the screen, and the median alone is
        // only exact to a millisecond.
        let usual = self.pictures.at(0.5);
        let near = usual.saturating_sub(1)..=(usual + 1).min(Spread::MOST);
        let (count, time) = near.fold((0.0, 0.0), |(n, t), ms| (n + f64::from(self.pictures.counts[ms]), t + ms as f64 * f64::from(self.pictures.counts[ms])));
        let rate = 1000.0 / (time / count).max(1.0);
        let rates = [30, 50, 60, 72, 75, 90, 100, 120, 144, 165, 240];
        rates.into_iter().min_by(|a, b| (f64::from(*a) - rate).abs().total_cmp(&(f64::from(*b) - rate).abs())).filter(|r| (f64::from(*r) / rate - 1.0).abs() < 0.05)
    }
    fn summary(&self, online: bool) -> Value {
        let mut pictures = self.pictures.summary();
        if !pictures.is_null() {
            pictures["over 25"] = json!(self.pictures.over(25));
        }
        let mut connection = if online { self.connection.summary() } else { Value::Null };
        if !connection.is_null() {
            connection["lost"] = json!(self.lost);
        }
        json!({ "pictures": pictures, "keys": self.keys.summary(), "draw": self.draw.summary(), "connection": connection })
    }
}

#[derive(Default)]
pub struct Feedback {
    lag: Lag,
    pub journal: Journal,
    suggestion: bool,
    /// Only used where the platform has no text box of its own.
    text: String,
    sending: Sending,
    report: Option<Posted>,
    log: Option<Posted>,
    pictures: Pictures,
    /// The last keys and turn that were noted.
    keys: u32,
    turn: i8,
}
impl Feedback {
    pub fn new() -> Feedback {
        let journal = Journal { on: platform::load("ss11-logging").as_deref() == Some("on"), ..Journal::default() };
        Feedback { journal, ..Feedback::default() }
    }
    /// For tests.
    pub fn state(&self) -> Value {
        json!({ "logging": self.journal.on, "rows": self.journal.rows.len(), "sending": format!("{:?}", self.sending), "suggestion": self.suggestion })
    }
}

impl Ui {
    // The log

    fn logging(&self) -> bool {
        self.feedback.journal.on && self.mode != Mode::Academy && self.mode != Mode::Sandbox && matches!(self.screen, Screen::Launch | Screen::Fight)
    }
    /// `change` is 0 for released, 1 for pressed and 2 for still held although the game had let go of it. Only keys of
    /// the game are kept, by what they do.
    pub fn log_key(&mut self, code: &str, change: u8) {
        if !self.logging() {
            return;
        }
        let place = self.bindings.iter().enumerate().find_map(|(i, row)| Some((i, row.iter().position(|b| b == code)?)));
        if let Some((side, k)) = place {
            let late = self.key_late.round();
            self.feedback.journal.note("key", json!([side, k, change, late]));
            if change == 1 && self.screen == Screen::Fight {
                self.feedback.lag.waiting.push(platform::now() * 1000.0 - self.key_late);
            }
        }
    }
    pub fn log_event(&mut self, event: &[&str]) {
        if self.logging() {
            self.feedback.journal.note("event", json!(event));
        }
    }
    /// The start or the end of a stall, which matters on every screen of a fight.
    pub fn log_stall(&mut self, details: Value) {
        self.feedback.journal.note("stall", details);
    }
    /// What the player's own ship does with the keys, and how evenly the pictures come. Called once for each picture.
    pub fn log_picture(&mut self, sec: f64) {
        if !self.logging() || self.screen != Screen::Fight {
            return;
        }
        let keys = self.read_keys(0) & ((1 << ACTIONS) - 1);
        let turn = self.game.as_ref().map_or(0, |g| g.ship(0).steer_dir);
        let f = &mut self.feedback;
        if keys != std::mem::replace(&mut f.keys, keys) {
            f.journal.note("keys", json!(keys));
        }
        if turn != std::mem::replace(&mut f.turn, turn) {
            f.journal.note("turn", json!(turn));
        }
        let (p, gap) = (&mut f.pictures, sec * 1000.0);
        if p.count == 0 {
            p.since = self.clock;
        }
        p.count += 1;
        p.worst = p.worst.max(gap);
        p.slow += u32::from(gap > 25.0);
        if self.clock - p.since > 5.0 {
            let p = std::mem::take(p);
            f.journal.note("pictures", json!([p.count, p.worst.round(), p.slow]));
        }
    }
    /// The client calls this after each picture: how long after the last one it came, and when work on it began. All
    /// times are in milliseconds.
    pub fn picture_drawn(&mut self, gap: f64, began: f64) {
        if !self.logging() || self.screen != Screen::Fight {
            return;
        }
        if gap > 50.0 {
            self.log_event(&["slow picture", &format!("{gap:.0}")]);
        }
        let now = platform::now() * 1000.0;
        let lag = &mut self.feedback.lag;
        lag.pictures.add(gap);
        lag.draw.add(now - began);
        for pressed in lag.waiting.drain(..) {
            lag.keys.add(now - pressed);
        }
    }
    /// A round trip of keys to the server, in seconds.
    pub fn log_round_trip(&mut self, took: f64) {
        if self.logging() {
            self.feedback.lag.connection.add(took * 1000.0);
        }
    }
    pub fn log_lost(&mut self) {
        if self.logging() {
            self.feedback.lag.lost += 1;
        }
    }
    /// Sends the log once a fight is over. `next` is the screen that opens now.
    pub fn end_log(&mut self, next: Screen) {
        use Screen::*;
        // These also open in the middle of a fight.
        let inside = matches!(next, Launch | Fight | Pause | Controls | Quit | Deploy | Pass | Ready | ResumeReady | Waiting);
        if !inside {
            self.end_stall("fight over");
        }
        // A few rows come from a countdown that was left again.
        if inside || !self.feedback.journal.on || self.feedback.journal.rows.len() < 5 {
            return;
        }
        let actions: [&str; ACTIONS] =
            ["thrust", "left", "right", "weapon 1", "weapon 2", "weapon 3", "weapon 4", "ability 1", "ability 2", "jump", "ability 3", "reverse"];
        let (browser, system) = platform::browser();
        let about = json!({
            "mode": format!("{:?}", self.mode), "solo": self.solo, "seat": self.online.seat(), "actions": actions,
            "device": { "browser": browser, "system": system, "screen hz": self.feedback.lag.screen_rate(), "graphics chip": self.graphics_chip, "direct": self.direct },
            "lag": self.feedback.lag.summary(self.mode == Mode::Online),
            "rows": "Time in milliseconds, kind, details.",
            "key": "side, action, 0 released / 1 pressed / 2 held but ignored, milliseconds from the key press until the game saw it",
            "keys": "the keys the game uses from now on, as bits",
            "turn": "the way the own ship turns from now on",
            "pictures": "pictures in the last 5 seconds, longest gap in milliseconds, gaps over 25",
            "step": "online: step, keys as bits. Only changes.",
            "stall": "online: no news for a second. At the end, in milliseconds: silent until news came back, all until the fight was current, news skipped, pictures drawn meanwhile and the longest gap between them, whether the browser was offline or the connection closed, and requests to the page's web site and to the server: when, and how long until an answer (null if none came)",
            "news": "online: server step, keys the server used for the step before, keys sent for it (null if none), steps played ahead, server time in seconds",
        });
        let log = self.feedback.journal.take(&about);
        (self.feedback.pictures, self.feedback.lag, self.feedback.keys, self.feedback.turn) = Default::default();
        self.feedback.log = Some(self.mail(Message::Log(log)));
    }
    fn mail(&self, message: Message) -> Posted {
        let (uri, database) = crate::online::server();
        post(&uri, &database, platform::load_tab(&crate::online::token_key()), message, CLIENT.into(), version())
    }
    fn switch_logging(&mut self) {
        let j = &mut self.feedback.journal;
        j.on = !j.on;
        j.clear();
        self.feedback.lag = Lag::default();
        let j = &self.feedback.journal;
        platform::store("ss11-logging", if j.on { "on" } else { "off" });
    }

    /// Looks for the server's answers.
    pub fn poll_feedback(&mut self) {
        // The same player should send everything, because the server limits how much one may send. A match may have saved
        // its player meanwhile, and that one must stay.
        let keep = |token: Option<String>| {
            let key = crate::online::token_key();
            if let Some(token) = token.filter(|_| platform::load_tab(&key).is_none()) {
                platform::store_tab(&key, &token);
            }
        };
        if let Some((_, token)) = self.feedback.log.as_ref().and_then(Posted::answer) {
            // A log that did not arrive is lost. It is not worth bothering anyone.
            self.feedback.log = None;
            keep(token);
        }
        let answer = self.feedback.report.as_ref().and_then(Posted::answer);
        if let Some((result, token)) = answer {
            self.feedback.report = None;
            keep(token);
            self.feedback.sending = match result {
                Ok(()) => {
                    self.feedback.text.clear();
                    platform::clear_box();
                    Sending::Sent
                }
                Err(e) => Sending::Failed(cut(&e.to_uppercase(), 70).into()),
            };
        } else if matches!(self.feedback.sending, Sending::Waiting(since) if platform::now() - since > PATIENCE) {
            self.feedback.report = None;
            self.feedback.sending = Sending::Failed(crate::net::UNREACHABLE.into());
        }
    }

    // Screens

    /// The two entries of the main menu.
    pub fn feedback_menu(&mut self) {
        self.button("BUGS + SUGGESTIONS", [790.0, 486.0, 437.0, 52.0], PAPER, 3.0, |ui| {
            if ui.feedback.sending == Sending::Sent {
                ui.feedback.sending = Sending::Writing;
            }
            ui.go(Screen::Report);
        });
        let on = self.feedback.journal.on;
        let [x, y, w, h] = [790.0, 554.0, 437.0, 106.0];
        let over = self.hot(x, y, w, h, Ui::switch_logging);
        self.panel(x, y, w, h, if over { WHITE } else { EDGE }, rgba(0x060b14e8));
        self.txt("ALLOW DEBUG LOGGING", x + 18.0, y + 22.0, WHITE, 2.0);
        // A switch: the knob is on the right and lit when it is on.
        self.txt(if on { "ON" } else { "OFF" }, x + 290.0, y + 22.0, if on { ICE } else { DIM }, 2.0);
        self.panel(x + 347.0, y + 14.0, 72.0, 30.0, if on { ICE } else { DIM }, if on { rgb(0x1f5a86) } else { rgb(0x151d29) });
        self.panel(x + if on { 389.0 } else { 351.0 }, y + 18.0, 26.0, 22.0, WHITE, if on { ICE } else { DIM });
        self.txt("THIS ANONYMOUS DATA HELPS US", x + 18.0, y + 58.0, PAPER, 2.0);
        self.txt("MAKE THE GAME BETTER, FASTER.", x + 18.0, y + 78.0, PAPER, 2.0);
    }
    pub fn report_view(&mut self) {
        self.shade_title("BUGS + SUGGESTIONS", "PLEASE LEAVE OUT NAMES AND OTHER PERSONAL DETAILS.");
        for (i, name) in ["BUG", "SUGGESTION"].into_iter().enumerate() {
            let chosen = self.feedback.suggestion == (i == 1);
            self.button(name, [190.0 + 460.0 * i as f64, 194.0, 440.0, 50.0], if chosen { ICE } else { rgb(0x6d7884) }, 3.0, move |ui| {
                ui.feedback.suggestion = i == 1;
                platform::focus_box();
            });
        }
        let text = platform::box_text();
        let own = text.is_none();
        let text = text.unwrap_or_else(|| self.feedback.text.clone());
        let [x, y, w, h] = FIELD;
        self.panel(x, y, w, h, ICE, DARK);
        if own {
            let mark = if (self.clock * 6.0).sin() > 0.0 { "_" } else { "" };
            let lines = wrap_text(&format!("{text}{mark}"), 72);
            // The end is where the writing happens.
            let from = lines.len().saturating_sub(10);
            for (i, line) in lines[from..].iter().enumerate() {
                self.txt(line, x + 16.0, y + 16.0 + 21.0 * i as f64, WHITE, 2.0);
            }
        }
        let count = text.chars().count();
        self.txt_right(&format!("{count} / {REPORT_LETTERS}"), x + w, y + h + 10.0, DIM, 2.0);
        let (note, ink) = match &self.feedback.sending {
            Sending::Writing => ("", DIM),
            Sending::Waiting(_) => ("SENDING...", DIM),
            Sending::Sent => ("THANK YOU. YOUR REPORT WAS SENT.", ICE),
            Sending::Failed(why) => (why.as_str(), RED),
        };
        // A thank-you or an error belongs to the text before.
        let (note, ready) = (note.to_string(), !text.trim().is_empty() && !matches!(self.feedback.sending, Sending::Waiting(_)));
        self.txt(&note, x, y + h + 10.0, ink, 2.0);
        self.button_if(ready, "SEND", [344.0, 546.0, 592.0, 52.0], ICE, 3.0, move |ui| {
            let kind = if ui.feedback.suggestion { Message::Suggestion } else { Message::Bug };
            ui.feedback.sending = Sending::Waiting(platform::now());
            ui.feedback.report = Some(ui.mail(kind(text)));
        });
        self.button("BACK", [490.0, 616.0, 300.0, 44.0], PAPER, 2.0, |ui| ui.go(Screen::Home));
    }
    /// Text from the keyboard, where the platform has no text box of its own.
    pub fn type_text(&mut self, text: &str) {
        if self.screen == Screen::Report && !matches!(self.feedback.sending, Sending::Waiting(_)) {
            let room = REPORT_LETTERS.saturating_sub(self.feedback.text.chars().count());
            self.feedback.text.extend(text.chars().filter(|c| !c.is_control()).take(room));
        }
    }
    pub fn report_key(&mut self, code: &str) {
        match code {
            "Escape" => self.go(Screen::Home),
            _ if matches!(self.feedback.sending, Sending::Waiting(_)) => {}
            "Backspace" => {
                self.feedback.text.pop();
            }
            "Enter" | "NumpadEnter" if self.feedback.text.chars().count() < REPORT_LETTERS => self.feedback.text.push('\n'),
            _ => {}
        }
    }
}

/// Breaks text into lines of at most `most` characters, between words where possible.
fn wrap_text(text: &str, most: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut rest: Vec<char> = part.chars().collect();
        while rest.len() > most {
            let at = rest[..most].iter().rposition(|c| *c == ' ').map_or(most, |i| i + 1);
            lines.push(rest.drain(..at).collect());
        }
        lines.push(rest.into_iter().collect());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_log_only_while_it_is_allowed_and_within_the_limit() {
        let mut j = Journal::default();
        j.note("event", json!(["nothing"]));
        assert!(j.rows.is_empty());
        j.on = true;
        for i in 0..20_000 {
            j.note("event", json!([i, "caf\u{e9} \u{1b}[2J \" \\"]));
        }
        let log = j.take(&json!({ "mode": "Standard" }));
        assert!(log.len() < 64 * 1024 && log.bytes().all(|b| (b' '..=b'~').contains(&b)));
        let all: Value = serde_json::from_str(&log).unwrap();
        let rows = all["rows"].as_array().unwrap();
        assert_eq!(rows.last().unwrap()[2], 19_999);
        assert!(rows.len() > 500 && j.bytes == 0);
    }
    #[test]
    fn breaks_lines_between_words() {
        assert_eq!(wrap_text("one two three\n\nx", 8), ["one two ", "three", "", "x"]);
        assert_eq!(wrap_text("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    }
    #[test]
    fn takes_text_from_the_keyboard() {
        let mut ui = Ui::new();
        ui.type_text("not on this screen");
        ui.go(Screen::Report);
        for (code, text) in [("KeyM", "m"), ("Enter", "\r"), ("KeyA", "\u{e9}!"), ("Backspace", "\u{8}")] {
            ui.key_down(code, false);
            ui.type_text(text);
        }
        assert_eq!(ui.feedback.text, "m\n\u{e9}");
        ui.type_text(&"x".repeat(2000));
        assert_eq!(ui.feedback.text.chars().count(), REPORT_LETTERS);
        ui.draw(0.0);
        ui.key_down("Escape", false);
        assert_eq!(ui.screen, Screen::Home);
    }
    #[test]
    fn sums_up_times() {
        let mut lag = Lag::default();
        assert!(lag.summary(true)["pictures"].is_null() && lag.screen_rate().is_none());
        // A 60 Hz screen: 16.7 ms, with 10 late pictures and a hidden window.
        for i in 0..200 {
            lag.pictures.add(if i % 20 == 0 { 33.3 } else { 16.4 + f64::from(i % 3) * 0.3 });
        }
        lag.connection.add(48.6);
        let all = lag.summary(true);
        assert_eq!(all["pictures"], json!({ "count": 200, "usual": 17, "slow": 17, "worst": 33, "over 25": 10 }));
        assert_eq!(all["connection"], json!({ "count": 1, "usual": 49, "slow": 49, "worst": 49, "lost": 0 }));
        assert!(all["keys"].is_null() && lag.summary(false)["connection"].is_null());
        assert_eq!(lag.screen_rate(), Some(60));
        lag.pictures.add(5000.0);
        lag.connection.add(16_400.0);
        let all = lag.summary(true);
        assert_eq!(all["pictures"], json!({ "count": 200, "usual": 17, "slow": 17, "worst": 33, "over 25": 10, "over 1000": 1, "longest": 5000.0 }));
        assert_eq!(all["connection"], json!({ "count": 1, "usual": 49, "slow": 49, "worst": 49, "lost": 0, "over 1000": 1, "longest": 16400.0 }));
        let mut fast = Lag::default();
        (0..300).for_each(|i| fast.pictures.add(if i % 17 < 16 { 7.0 } else { 6.0 }));
        assert_eq!(fast.screen_rate(), Some(144));
    }
}
