//! Lists how long each system of Bevy takes for a picture. Only builds with `--features profile` contain this. It writes
//! profile.txt with the times between second 10 and second 60, without the time of other systems that ran inside.
use bevy::log::tracing::{field::{Field, Visit}, span, Subscriber};
use bevy::log::tracing_subscriber::{layer::Context, registry::LookupSpan, Layer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{Debug, Write};
use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();
#[derive(Default)]
struct Times {
    /// The spans that are open, when each began, and the time that others took inside.
    open: Vec<(usize, f64, f64)>,
    names: HashMap<String, usize>,
    all: Vec<(f64, u32)>,
    written: bool,
}
thread_local!(static TIMES: RefCell<Times> = RefCell::default());

/// The place of the span's name in the list.
struct Name(usize);
struct Find(String);
impl Visit for Find {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let _ = write!(self.0, " {}={value:?}", field.name());
    }
}
pub struct Profile;
impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Profile {
    fn on_new_span(&self, attrs: &span::Attributes<'_>, id: &span::Id, ctx: Context<'_, S>) {
        let mut find = Find(attrs.metadata().name().into());
        attrs.record(&mut find);
        if let Some(span) = ctx.span(id) {
            let place = TIMES.with_borrow_mut(|t| {
                let next = t.names.len();
                *t.names.entry(find.0).or_insert(next)
            });
            span.extensions_mut().insert(Name(place));
        }
    }
    fn on_enter(&self, id: &span::Id, ctx: Context<'_, S>) {
        let place = ctx.span(id).and_then(|s| s.extensions().get::<Name>().map(|n| n.0)).unwrap_or(0);
        let now = START.get_or_init(Instant::now).elapsed().as_secs_f64();
        TIMES.with_borrow_mut(|t| t.open.push((place, now, 0.0)));
    }
    fn on_exit(&self, _: &span::Id, _: Context<'_, S>) {
        let now = START.get_or_init(Instant::now).elapsed().as_secs_f64();
        TIMES.with_borrow_mut(|t| {
            let Some((place, began, inside)) = t.open.pop() else { return };
            if let Some(outer) = t.open.last_mut() {
                outer.2 += now - began;
            }
            if (10.0..60.0).contains(&now) {
                if t.all.len() <= place {
                    t.all.resize(place + 1, (0.0, 0));
                }
                let sum = &mut t.all[place];
                (sum.0, sum.1) = (sum.0 + now - began - inside, sum.1 + 1);
            } else if now >= 60.0 && !t.written && !t.all.is_empty() {
                t.written = true;
                let mut rows: Vec<_> = t.names.iter().filter_map(|(name, place)| Some((name, *t.all.get(*place)?))).filter(|r| r.1.1 > 0).collect();
                rows.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
                let text: String = rows.iter().map(|(n, (s, c))| format!("{:.3} {c} {n}\n", s * 1000.0)).collect();
                let _ = std::fs::write("profile.txt", text);
            }
        });
    }
}
