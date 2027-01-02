//! Plays online matches between automatic players in one program, and measures how long a turn key takes from one player to
//! the other one's picture. Both sides share a clock, so this is the real one-way time. Only the desktop build with
//! `--features measure` contains it. With `--code=ABCDE`, one player joins that room instead. `cargo run -p game --release --features measure --example relay -- --server=...`
use crate::app::{Screen, Ui};
use crate::net::Status;
use crate::platform::{self, option};
use shared::catalog::Item::W14;
use shared::edits::Edit;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

#[derive(Default)]
struct Log {
    /// When a turn key went down, and which way it turns.
    pressed: Vec<(f64, i8)>,
    /// When a picture first showed the other ship turning another way.
    turned: Vec<(f64, i8)>,
    /// When this player was fighting with the enemy in sight.
    fighting: Vec<(f64, bool)>,
    /// When news arrived, and whether the server had this player's keys in time for it.
    news: Vec<(f64, bool)>,
    margins: Vec<f64>,
    delay: f64,
    frames: Vec<f64>,
}

fn number(name: &str, usual: f64) -> f64 {
    option(name).and_then(|t| t.parse().ok()).unwrap_or(usual)
}

fn play(first: bool, until: f64, fps: f64, mut code: impl FnMut(Option<&str>) -> Option<String>) -> Log {
    let mut ui = Ui::new();
    ui.sound.on = false;
    let (mut log, mut last, mut due) = (Log::default(), platform::now(), platform::now());
    let (mut turn, mut next, mut shown, mut fighting, mut told) = (0i8, 0.0, 0i8, false, false);
    while platform::now() < until {
        due += 1.0 / fps;
        let wait = due - platform::now();
        if wait > 0.0 { std::thread::sleep(Duration::from_secs_f64(wait)) } else { due = platform::now() }
        let now = platform::now();
        // The press happened at some moment since the last picture, like a real one.
        if now >= next && ui.screen == Screen::Fight {
            let old = turn;
            turn = if old > 0 { -1 } else { 1 };
            if old != 0 {
                ui.key_up(if old > 0 { "KeyD" } else { "KeyA" });
            }
            ui.key_down(if turn > 0 { "KeyD" } else { "KeyA" }, false);
            log.pressed.push((next.max(last), turn));
            next = now + 0.25 + platform::random() * 0.3;
        }
        ui.frame(now - last);
        last = now;
        log.frames.push(platform::now() - now);
        match ui.screen {
            Screen::Home => ui.open_online(),
            Screen::Online if ui.online.ready() => {
                if first { ui.relay_create() } else if let Some(c) = code(None) { ui.relay_join(c) }
            }
            Screen::Lobby if first && !told => {
                code(Some(&ui.online.room_code()));
                told = true;
            }
            Screen::Choose => ui.online_pick(),
            Screen::Bay => ui.relay_fleet(),
            Screen::Deploy => ui.online_dispatch(),
            Screen::Results => ui.online_next(),
            _ => {}
        }
        let sight = ui.screen == Screen::Fight && ui.online.sees_foe();
        if sight != fighting {
            fighting = sight;
            log.fighting.push((platform::now(), sight));
        }
        if let (true, Some(g)) = (sight, &ui.game) {
            let dir = g.ship(1).steer_dir;
            if dir != shown {
                shown = dir;
                log.turned.push((platform::now(), dir));
            }
            log.margins.push(ui.online.margin());
        }
    }
    log.news = std::mem::take(&mut ui.online.measured_news);
    log.delay = ui.online.delay();
    ui.close_online();
    std::thread::sleep(Duration::from_millis(300));
    log
}

/// From each press to the first picture of the other player that shows it, in milliseconds.
fn delays(from: &Log, to: &Log) -> Vec<f64> {
    let fighting = |log: &Log, t: f64| log.fighting.iter().rev().find(|f| f.0 <= t).is_some_and(|f| f.1);
    let mut all = Vec::new();
    for (i, (at, dir)) in from.pressed.iter().enumerate() {
        let end = from.pressed.get(i + 1).map_or(f64::INFINITY, |p| p.0);
        // Only presses in the middle of a fight say something about the connection.
        if !fighting(from, *at) || !fighting(to, *at) || !fighting(to, at + 0.24) || !fighting(from, at + 0.24) {
            continue;
        }
        if let Some(t) = to.turned.iter().find(|t| t.0 > *at && t.1 == *dir).filter(|t| t.0 < end + 0.25) {
            all.push((t.0 - at) * 1000.0);
        }
    }
    all
}
fn spread(mut all: Vec<f64>) -> String {
    if all.is_empty() {
        return "nothing".into();
    }
    all.sort_by(f64::total_cmp);
    let at = |part: f64| all[((all.len() - 1) as f64 * part) as usize];
    let mean = all.iter().sum::<f64>() / all.len() as f64;
    format!("mean {mean:.1}  median {:.1}  p95 {:.1}  p99 {:.1}  most {:.1}  of {}", at(0.5), at(0.95), at(0.99), at(1.0), all.len())
}

pub fn run() {
    if let Some(code) = option("code") {
        play(false, platform::now() + number("seconds", 40.0), number("fps", 60.0), move |_| Some(code.clone()));
        return;
    }
    let (matches, seconds, fps) = (number("matches", 1.0) as usize, number("seconds", 40.0), number("fps", 60.0));
    let until = platform::now() + seconds;
    let players: Vec<_> = (0..matches)
        .map(|_| {
            let (tell, hear): (Sender<String>, Receiver<String>) = channel();
            let a = std::thread::spawn(move || {
                play(true, until, fps, move |c| {
                    c.map(|c| tell.send(c.into()).ok());
                    None
                })
            });
            let b = std::thread::spawn(move || play(false, until, fps, move |_| hear.try_recv().ok()));
            (a, b)
        })
        .collect();
    let (mut relay, mut gaps, mut margins, mut round, mut frames) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut news, mut late) = (0, 0);
    for (a, b) in players {
        let (a, b) = (a.join().unwrap(), b.join().unwrap());
        relay.extend(delays(&a, &b));
        relay.extend(delays(&b, &a));
        for log in [a, b] {
            // A longer gap is a countdown or a choice, not the rate.
            gaps.extend(log.news.windows(2).map(|w| (w[1].0 - w[0].0) * 1000.0).filter(|g| *g < 1000.0));
            news += log.news.len();
            late += log.news.iter().filter(|n| !n.1).count();
            margins.extend(log.margins);
            round.push(log.delay * 1000.0);
            frames.extend(log.frames.iter().map(|f| f * 1000.0));
        }
    }
    let rate = 1000.0 * gaps.len() as f64 / gaps.iter().sum::<f64>();
    println!("key to the other player's picture, ms: {}", spread(relay));
    println!("time between news, ms:                 {}", spread(gaps));
    println!("news a second: {rate:.1}   keys too late: {late} of {news}");
    println!("steps kept spare:                      {}", spread(margins));
    println!("round trip, ms:                        {}", spread(round));
    println!("the game's work for a picture, ms:     {}", spread(frames));
}

impl Ui {
    fn relay_create(&mut self) {
        self.relay_ask(crate::net::Request::CreateRoom { name: String::new() });
    }
    fn relay_join(&mut self, code: String) {
        self.relay_ask(crate::net::Request::JoinRoom { name: String::new(), code });
    }
    fn relay_fleet(&mut self) {
        let mut edits = Vec::new();
        for slot in 0..2 {
            edits.extend([Edit::BuyHull { slot, hull: 0 }, Edit::AddLevel { slot, item: W14 }]);
        }
        self.relay_ask(crate::net::Request::SubmitFleet { edits: shared::encode(&edits), lead: 0 });
    }
}
impl crate::online::Online {
    fn ready(&self) -> bool {
        self.status() == Status::Ready
    }
}
