//! What to do when the server's news stops in the middle of a fight. The connection often stays open then: once the
//! network works again, all the old news arrives in order, as fast as the network allows. Showing it would play the fight
//! back in fast motion, so it is held back until the newest one is current again.
use crate::platform::{self, Probe};
use serde_json::{json, Value};

/// Seconds without news before the player is told. In a fight, news comes at least 10 times a second, and usually 30 times.
pub const NOTICE: f64 = 1.0;
/// News this many seconds older than usual is current again.
const CURRENT: f64 = 0.3;
/// A pause this long separates one burst of old news from the next.
const QUIET: f64 = 0.25;
/// If the news is not getting any newer for this long, the connection has become slower for good.
const PATIENCE: f64 = 0.5;
/// When to look for the cause, in seconds since the last news, if the player allows logs.
const LOOKS: [f64; 4] = [2.0, 5.0, 10.0, 20.0];

/// The times of one piece of news. `sent` and `starts` are the server's, `heard` and `before` this computer's.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beat {
    pub sent: f64,
    pub heard: f64,
    /// When the news before this one arrived, even if nobody looked at it.
    pub before: f64,
    /// The end of the countdown. There is no news until then.
    pub starts: f64,
    /// The fight stands still until somebody has chosen a ship: this player, or the other one.
    pub waits_for_me: bool,
    pub waits_for_foe: bool,
}
impl Beat {
    /// From when on the next news is missing. `lead` is how far the server's clock is ahead of this one.
    fn due(&self, lead: f64) -> Option<f64> {
        (!self.waits_for_me && !self.waits_for_foe).then(|| self.heard.max(self.starts - lead))
    }
}

/// How a look at some server went.
struct Look {
    began: f64,
    probe: Probe,
}
impl Look {
    fn result(&self, since: f64) -> Value {
        let took = self.probe.answer().map(|(ok, at)| if ok { json!(ms(at - self.began)) } else { json!("failed") });
        json!([ms(self.began - since), took])
    }
}
fn ms(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

/// One stall, from the last news before it until the fight is current again. `T` is the news itself.
pub struct Stall<T> {
    /// When news was missing first.
    pub since: f64,
    /// When the first news after the silence arrived, and when the latest one did.
    back: Option<f64>,
    last: f64,
    newest: Option<(Beat, T)>,
    /// How old the news was at best since it came back, and when it last got better.
    age: f64,
    better: f64,
    pub skipped: u32,
    // For the log.
    pictures: u32,
    picture: f64,
    longest: f64,
    offline: bool,
    closed: bool,
    page: Vec<Look>,
    server: Vec<Look>,
}
impl<T> Stall<T> {
    /// Tells whether news is missing at a time: `now`, or when the next news arrived. Returns since when.
    pub fn silence(latest: &Beat, lead: f64, now: f64) -> Option<f64> {
        latest.due(lead).filter(|due| now - due > NOTICE)
    }
    pub fn new(since: f64, now: f64) -> Stall<T> {
        Stall {
            since, back: None, last: since, newest: None, age: f64::INFINITY, better: now, skipped: 0, pictures: 0, picture: now, longest: 0.0,
            offline: false, closed: false, page: Vec::new(), server: Vec::new(),
        }
    }
    /// Takes news that has arrived. Returns it once it is time to go on with it.
    pub fn hear(&mut self, beat: Beat, lead: f64, news: T) -> Option<T> {
        if self.back.is_none() || beat.heard - self.last > QUIET {
            (self.age, self.better) = (f64::INFINITY, beat.heard);
        }
        self.back.get_or_insert(beat.heard);
        self.last = beat.heard;
        let age = beat.heard + lead - beat.sent;
        if age < self.age - 0.05 {
            (self.age, self.better) = (age, beat.heard);
        }
        self.skipped += u32::from(self.newest.take().is_some());
        // While this player has to choose a ship, nothing newer can come.
        if age < CURRENT || beat.waits_for_me || beat.heard - self.better > PATIENCE {
            return Some(news);
        }
        self.newest = Some((beat, news));
        None
    }
    /// Called for every picture. Returns old news if no newer one is to be expected, because the fight stands still.
    pub fn look(&mut self, lead: f64, now: f64) -> Option<T> {
        self.pictures += 1;
        self.longest = self.longest.max(now - self.picture);
        self.picture = now;
        let (beat, _) = self.newest.as_ref()?;
        let still = beat.due(lead).is_none_or(|due| due > now);
        if still && now - self.last > QUIET { self.newest.take().map(|(_, news)| news) } else { None }
    }
    /// Finds out whether the computer is offline, and whether the page's own web site and the game server answer over
    /// connections of their own.
    pub fn investigate(&mut self, now: f64, closed: bool, server: &str) {
        self.closed |= closed;
        self.offline |= !platform::online();
        let due = LOOKS.get(self.page.len()).is_some_and(|at| now - self.since > *at);
        if self.back.is_none() && due {
            self.page.push(Look { began: now, probe: platform::probe(None) });
            self.server.push(Look { began: now, probe: platform::probe(Some(&format!("{server}/v1/ping"))) });
        }
    }
    /// What the log says about it.
    pub fn summary(&self, now: f64, ending: &str) -> Value {
        let all = |looks: &[Look]| -> Vec<Value> { looks.iter().map(|l| l.result(self.since)).collect() };
        json!({
            "ending": ending, "silent": ms(self.back.unwrap_or(now) - self.since), "all": ms(now - self.since), "skipped": self.skipped,
            "pictures": self.pictures, "longest picture": ms(self.longest), "offline": self.offline, "connection closed": self.closed,
            "page": all(&self.page), "server": all(&self.server),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAD: f64 = 1000.0;
    /// News that the server sent at `sent` by this computer's clock, and that arrived at `heard`.
    fn beat(sent: f64, heard: f64) -> Beat {
        Beat { sent: sent + LEAD, heard, before: heard, ..Beat::default() }
    }
    fn stall() -> Stall<f64> {
        Stall::new(10.0, 11.1)
    }

    #[test]
    fn notices_missing_news_only_when_some_is_due() {
        let silent = |b: &Beat, now| Stall::<()>::silence(b, LEAD, now);
        let b = beat(10.0, 10.0);
        assert_eq!(silent(&b, 10.9), None);
        assert_eq!(silent(&b, 11.1), Some(10.0));
        // The countdown takes 2.5 seconds.
        let countdown = Beat { starts: 12.5 + LEAD, ..b };
        assert_eq!(silent(&countdown, 13.4), None);
        assert_eq!(silent(&countdown, 13.6), Some(12.5));
        // Choosing a ship takes as long as it takes.
        assert_eq!(silent(&Beat { waits_for_me: true, ..b }, 99.0), None);
        assert_eq!(silent(&Beat { waits_for_foe: true, ..b }, 99.0), None);
    }
    #[test]
    fn holds_old_news_back_until_it_is_current() {
        // Like on 2027-01-02: silence for 16 seconds, then everything within one.
        let mut s = stall();
        let mut shown = Vec::new();
        for i in 1..=510 {
            let sent = 10.0 + f64::from(i) / 30.0;
            shown.extend(s.hear(beat(sent, 26.0 + f64::from(i) / 510.0), LEAD, sent));
            if !shown.is_empty() {
                break;
            }
            assert!(s.look(LEAD, 26.0 + f64::from(i) / 510.0).is_none());
        }
        assert!(shown.len() == 1 && shown[0] > 26.6, "{shown:?}");
        assert!(s.skipped > 450);
        assert_eq!(s.summary(27.0, "")["silent"], 16002);
    }
    #[test]
    fn goes_on_with_old_news_when_the_fight_stands_still() {
        let mut s = stall();
        let old = beat(12.0, 20.0);
        assert!(s.hear(Beat { waits_for_foe: true, ..old }, LEAD, 1.0).is_none());
        assert!(s.look(LEAD, 20.1).is_none());
        assert_eq!(s.look(LEAD, 20.3), Some(1.0));
        assert_eq!(stall().hear(Beat { waits_for_me: true, ..old }, LEAD, 1.0), Some(1.0));
        // Otherwise a second silence only means that the network has failed again.
        let mut s = stall();
        assert!(s.hear(old, LEAD, 1.0).is_none() && s.look(LEAD, 29.0).is_none());
        // What comes then is news again, even though it is later than the one before.
        assert!(s.hear(beat(12.1, 29.0), LEAD, 1.0).is_none() && s.hear(beat(29.0, 29.1), LEAD, 2.0).is_some());
    }
    #[test]
    fn accepts_a_connection_that_stays_slower() {
        let mut s = stall();
        let at = (0..60).find(|i| s.hear(beat(12.0 + f64::from(*i) / 30.0, 12.5 + f64::from(*i) / 30.0), LEAD, 0.0).is_some());
        assert!(at.is_some_and(|i| (15..20).contains(&i)), "{at:?}");
    }
}
