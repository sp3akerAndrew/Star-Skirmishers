//! The game's only contact with SpacetimeDB. News collects in an inbox until the next picture asks for it.
use crate::module_bindings::*;
use crate::platform;
use spacetimedb_sdk::__codegen::InternalError;
use shared::fleet::Fleet;
use shared::sight::Sight;
use spacetimedb_sdk::{AutomaticReconnectOptions, DbContext, Table, Timestamp};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Off,
    Connecting,
    Ready,
    /// The connection is being restored.
    Lost,
    Failed,
}
/// What a player asks the server for.
#[derive(Clone, Debug)]
pub enum Request {
    CreateRoom { name: String },
    JoinRoom { name: String, code: String },
    Leave,
    PickFaction(u8),
    SubmitFleet { edits: Vec<u8>, lead: u8 },
    Unready,
    Keys { first: u32, keys: Vec<u16> },
    Replace(u8),
    NextSkirmish,
}
/// The state of a fight at one moment, as this player may see it.
#[derive(Clone, Debug)]
pub struct News {
    pub step: u32,
    /// The server's clock, in seconds, and this computer's when the news arrived.
    pub sent: f64,
    pub heard: f64,
    /// When the news before this one arrived.
    pub before: f64,
    /// Seconds until the fight starts.
    pub countdown: f64,
    pub sight: Sight,
}
impl News {
    fn read(row: &Snapshot, heard: f64, before: f64) -> Option<News> {
        let seconds = |t: &Timestamp| t.to_micros_since_unix_epoch() as f64 / 1e6;
        let countdown = (row.starts_at.to_micros_since_unix_epoch() - row.at.to_micros_since_unix_epoch()) as f64 / 1e6;
        Some(News { step: row.step, sent: seconds(&row.at), heard, before, countdown, sight: shared::decode(&row.sight)? })
    }
}
/// This player's fleet: at the start of the design phase, as designed, and the ship to start with.
pub struct Mine {
    pub base: Fleet,
    pub draft: Fleet,
    pub lead: u8,
}
/// The server's reply to a request.
pub struct Answer<T> {
    pub about: T,
    pub result: Result<(), String>,
    pub at: f64,
}

struct Inbox<T> {
    status: Status,
    changed: bool,
    /// With the times when they and the ones before them arrived.
    snapshots: Vec<(Snapshot, f64, f64)>,
    last: f64,
    answers: Vec<Answer<T>>,
    token: Option<String>,
    /// The player has moved on, so nothing here matters anymore.
    closed: bool,
}
/// Everything that happened since the last look.
pub struct Mail<T> {
    pub status: Status,
    pub changed: bool,
    pub news: Vec<News>,
    pub answers: Vec<Answer<T>>,
    pub token: Option<String>,
}

/// The connection, once there is one.
type Place = Arc<Mutex<Option<Arc<DbConnection>>>>;
type Shared<T> = Arc<Mutex<Inbox<T>>>;
fn open<T>(inbox: &Shared<T>) -> MutexGuard<'_, Inbox<T>> {
    inbox.lock().unwrap_or_else(|e| e.into_inner())
}

/// A connection. `T` tells what an answer belongs to.
pub struct Link<T> {
    inbox: Shared<T>,
    conn: Place,
}

fn watch<R, T: Table<Row = R>, I: Send + 'static>(table: &T, inbox: &Shared<I>) {
    let (new, old) = (inbox.clone(), inbox.clone());
    table.on_insert(move |_, _| open(&new).changed = true);
    table.on_delete(move |_, _| open(&old).changed = true);
}

impl<T: Send + 'static> Link<T> {
    pub fn connect(uri: &str, database: &str, token: Option<String>) -> Link<T> {
        let inbox = Inbox { status: Status::Connecting, changed: false, snapshots: Vec::new(), last: 0.0, answers: Vec::new(), token: None, closed: false };
        let link = Link { inbox: Arc::new(Mutex::new(inbox)), conn: Arc::new(Mutex::new(None)) };
        let (first, again, lost, failed) = (link.inbox.clone(), link.inbox.clone(), link.inbox.clone(), link.inbox.clone());
        let status = |next: bool| if next { Status::Lost } else { Status::Failed };
        // Without confirmed reads, news is shown as soon as it happens and not only once the server has stored it for good.
        let builder = DbConnection::builder()
            .with_uri(uri)
            .with_database_name(database)
            .with_token(token)
            .with_confirmed_reads(false)
            .with_automatic_reconnect_options(AutomaticReconnectOptions { min_delay: Duration::from_millis(500), max_delay: Duration::from_secs(3) })
            .on_connect(move |_, _, token| open(&first).token = Some(token.into()))
            .on_automatic_reconnect(move |_, _, token| open(&again).token = Some(token.into()))
            .on_disconnect(move |_, _, next| open(&lost).status = status(next.is_some()))
            .on_connect_error(move |_, _, next| open(&failed).status = status(next.is_some()));
        let (inbox, place) = (link.inbox.clone(), link.conn.clone());
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let ok = match builder.build().await {
                Ok(conn) => subscribe(conn, &inbox, &place).run_async().await.is_ok(),
                Err(_) => false,
            };
            finish(&inbox, ok);
        });
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            let ok = builder.build().is_ok_and(|conn| {
                let conn = subscribe(conn, &inbox, &place);
                while conn.advance_one_message_blocking().is_ok() {}
                false
            });
            finish(&inbox, ok);
        });
        link
    }

    pub fn mail(&self) -> Mail<T> {
        let mut inbox = open(&self.inbox);
        let ready = inbox.status == Status::Ready;
        let rows = std::mem::take(&mut inbox.snapshots);
        Mail {
            status: inbox.status,
            changed: ready && std::mem::take(&mut inbox.changed),
            news: rows.iter().filter_map(|(row, heard, before)| News::read(row, *heard, *before)).collect(),
            answers: std::mem::take(&mut inbox.answers),
            token: inbox.token.take(),
        }
    }
    fn with<R>(&self, f: impl FnOnce(&DbConnection) -> R) -> Option<R> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner()).as_deref().map(f)
    }
    pub fn room(&self) -> Option<Room> {
        self.with(|c| c.db.my_room().iter().next())?
    }
    pub fn seats(&self) -> Vec<SeatInfo> {
        self.with(|c| c.db.my_seats().iter().collect()).unwrap_or_default()
    }
    pub fn fleet(&self) -> Option<Mine> {
        let row = self.with(|c| c.db.my_fleet().iter().next())??;
        Some(Mine { base: shared::decode(&row.base)?, draft: shared::decode(&row.draft)?, lead: row.lead })
    }
    /// How many times a second the server sends news of a fight.
    pub fn updates(&self) -> Option<u32> {
        Some(self.with(|c| c.db.server_info().iter().next())??.updates)
    }
    /// The latest snapshot, for a player who returns to a fight.
    pub fn latest(&self) -> Option<News> {
        let now = platform::now();
        News::read(&self.with(|c| c.db.my_snapshot().iter().next())??, now, now)
    }

    pub fn send(&self, request: Request, about: T) {
        let inbox = self.inbox.clone();
        let reply = move |_: &ReducerEventContext, result: Result<Result<(), String>, InternalError>| {
            let result = result.unwrap_or_else(|e| Err(e.to_string()));
            open(&inbox).answers.push(Answer { about, result, at: platform::now() });
        };
        self.with(|c| {
            let r = &c.reducers;
            let sent = match request {
                Request::CreateRoom { name } => r.create_room_then(shared::VERSION, name, reply),
                Request::JoinRoom { name, code } => r.join_room_then(shared::VERSION, name, code, reply),
                Request::Leave => r.leave_match_then(reply),
                Request::PickFaction(faction) => r.pick_faction_then(faction, reply),
                Request::SubmitFleet { edits, lead } => r.submit_fleet_then(edits, lead, reply),
                Request::Unready => r.unready_then(reply),
                Request::Keys { first, keys } => r.send_input_then(first, keys, reply),
                Request::Replace(slot) => r.choose_replacement_then(slot, reply),
                Request::NextSkirmish => r.next_skirmish_then(reply),
            };
            if let Err(e) = sent {
                log::debug!("a request was not sent: {e}");
            }
        });
    }
    /// Leaves the match, if there is one, and hangs up once the server knows.
    pub fn close(self) {
        open(&self.inbox).closed = true;
        let playing = self.room().is_some();
        self.with(|c| {
            let hang_up = |ctx: &ReducerEventContext, _: Result<Result<(), String>, InternalError>| {
                let _ = ctx.disconnect();
            };
            if !playing || c.reducers.leave_match_then(hang_up).is_err() {
                let _ = c.disconnect();
            }
        });
    }
}

/// Asks for everything about this player, and keeps the connection for later.
fn subscribe<T: Send + 'static>(conn: DbConnection, inbox: &Shared<T>, place: &Place) -> Arc<DbConnection> {
    watch(&conn.db.my_room(), inbox);
    watch(&conn.db.my_seats(), inbox);
    watch(&conn.db.my_fleet(), inbox);
    let arrived = inbox.clone();
    conn.db.my_snapshot().on_insert(move |_, row| {
        let mut inbox = open(&arrived);
        // Nobody looks while the window is hidden.
        if inbox.snapshots.len() >= 240 {
            inbox.snapshots.remove(0);
        }
        let now = platform::now();
        let before = std::mem::replace(&mut inbox.last, now);
        inbox.snapshots.push((row.clone(), now, before));
        inbox.changed = true;
    });
    let (ready, failed) = (inbox.clone(), inbox.clone());
    conn.subscription_builder()
        .on_applied(move |_| {
            let mut inbox = open(&ready);
            inbox.status = Status::Ready;
            inbox.changed = true;
        })
        .on_error(move |_, _| open(&failed).status = Status::Failed)
        .add_query(|q| q.from.my_room().build())
        .add_query(|q| q.from.my_seats().build())
        .add_query(|q| q.from.my_fleet().build())
        .add_query(|q| q.from.my_snapshot().build())
        .add_query(|q| q.from.server_info().build())
        .subscribe();
    if open(inbox).closed {
        let _ = conn.disconnect();
    }
    let conn = Arc::new(conn);
    *place.lock().unwrap_or_else(|e| e.into_inner()) = Some(conn.clone());
    conn
}
fn finish<T>(inbox: &Shared<T>, ok: bool) {
    let mut inbox = open(inbox);
    if !ok && !inbox.closed {
        inbox.status = Status::Failed;
    }
}

pub const UNREACHABLE: &str = "COULD NOT REACH THE SERVER. TRY AGAIN.";
/// What a player tells us, without a match.
pub enum Message {
    Bug(String),
    Suggestion(String),
    Log(String),
}
/// The server's answer, and the player that the server knows this program as.
type Answered = (Result<(), String>, Option<String>);
/// A message on its way.
pub struct Posted(Arc<Mutex<(Option<Result<(), String>>, Option<String>)>>);
impl Posted {
    pub fn answer(&self) -> Option<Answered> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let result = state.0.take()?;
        Some((result, state.1.take()))
    }
}
/// Sends one message over a connection of its own, which also works while no match is open.
pub fn post(uri: &str, database: &str, token: Option<String>, message: Message, client: String, version: String) -> Posted {
    let state = Arc::new(Mutex::new((None, None)));
    let (answered, ended) = (state.clone(), state.clone());
    fn answer(state: &Mutex<(Option<Result<(), String>>, Option<String>)>, result: Result<(), String>) {
        // Only the first one counts. The end of the connection comes after the answer.
        state.lock().unwrap_or_else(|e| e.into_inner()).0.get_or_insert(result);
    }
    let builder = DbConnection::builder().with_uri(uri).with_database_name(database).with_token(token).on_connect(move |conn, _, token| {
        answered.lock().unwrap_or_else(|e| e.into_inner()).1 = Some(token.into());
        let reply = move |ctx: &ReducerEventContext, result: Result<Result<(), String>, InternalError>| {
            answer(&answered, result.unwrap_or_else(|_| Err(UNREACHABLE.into())));
            let _ = ctx.disconnect();
        };
        let r = &conn.reducers;
        let sent = match message {
            Message::Bug(text) => r.send_report_then(ReportKind::Bug, text, client, version, reply),
            Message::Suggestion(text) => r.send_report_then(ReportKind::Suggestion, text, client, version, reply),
            Message::Log(log) => r.send_debug_log_then(client, version, log, reply),
        };
        if sent.is_err() {
            let _ = conn.disconnect();
        }
    });
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(conn) = builder.build().await {
            let _ = conn.run_async().await;
        }
        answer(&ended, Err(UNREACHABLE.into()));
    });
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        if let Ok(conn) = builder.build() {
            while conn.advance_one_message_blocking().is_ok() {}
        }
        answer(&ended, Err(UNREACHABLE.into()));
    });
    Posted(state)
}
