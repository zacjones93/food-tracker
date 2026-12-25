//! Timers written into recipe instructions, such as `— set 20 minute timer —`.
use crate::{Fields, Screen, State, ui::*};
use rune::{El, TextEdit, Tx, icon, row, task};

type Id = [u8; 16];
const DASHES: [char; 3] = ['—', '–', '-'];
const DAY: f64 = 24. * 60. * 60.;

#[derive(Debug, PartialEq)]
pub enum Part {
    Text(String),
    Timer(u32),
}

#[derive(Clone, Copy, PartialEq)]
enum Job {
    Start(u32),
    Cancel,
    Refresh,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Status {
    Done,
    Denied,
    Unsupported,
    Failed,
}

#[derive(Default)]
pub struct Timers {
    running: Vec<Id>,
    pending: Option<(Job, task::Reply<(Status, Vec<Id>)>)>,
    next_check: f64,
}

#[cfg(test)]
impl Timers {
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// Splits a line around its timers. Both dashes are required, so ordinary
/// prose about setting a timer stays text.
pub fn parts(line: &str) -> Vec<Part> {
    fn text(parts: &mut Vec<Part>, value: &str) {
        let value = value.trim();
        if !value.is_empty() {
            parts.push(Part::Text(value.into()))
        }
    }
    // ASCII lowercasing keeps byte offsets valid in the original line.
    let lower = line.to_ascii_lowercase();
    let mut parts = vec![];
    let (mut start, mut from) = (0, 0);
    while let Some(set) = lower[from..].find("set ").map(|i| i + from) {
        from = set + 4;
        let Some(end) = lower[from..].find("timer").map(|i| i + from) else {
            break;
        };
        let before = line[start..set].trim_end();
        let after = line[end + 5..].trim_start();
        if before.ends_with(DASHES)
            && after.starts_with(DASHES)
            && let Some(seconds) = duration(&lower[from..end])
        {
            text(&mut parts, before.trim_end_matches(DASHES));
            parts.push(Part::Timer(seconds));
            start = line.len() - after.trim_start_matches(DASHES).len();
            from = start;
        }
    }
    text(&mut parts, &line[start..]);
    parts
}

fn duration(text: &str) -> Option<u32> {
    let mut words = text
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|w| !matches!(*w, "" | "a" | "and"))
        .peekable();
    words.peek()?;
    let mut total = 0.;
    while let Some(word) = words.next() {
        let amount: f64 = word.parse().ok()?;
        total += amount
            * match words.next()? {
                "h" | "hr" | "hrs" | "hour" | "hours" => 3600.,
                "m" | "min" | "mins" | "minute" | "minutes" => 60.,
                "s" | "sec" | "secs" | "second" | "seconds" => 1.,
                _ => return None,
            };
    }
    (1. ..=DAY).contains(&total).then_some(total as u32)
}

fn describe(seconds: u32) -> String {
    [
        (seconds / 3600, "hour"),
        (seconds / 60 % 60, "minute"),
        (seconds % 60, "second"),
    ]
    .iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, unit)| format!("{n} {unit}"))
    .collect::<Vec<_>>()
    .join(" ")
}

/// The same button always maps to the same alarm, so a running timer is
/// still recognised after the app restarts.
fn id(recipe: &str, index: usize, seconds: u32) -> Id {
    let hash = blake3::hash(format!("{recipe}\n{index}\n{seconds}").as_bytes());
    uuid::Builder::from_random_bytes(hash.as_bytes()[..16].try_into().unwrap())
        .into_uuid()
        .into_bytes()
}

/// Renders the recipe method. A timer appears where it was written.
pub fn method(s: &State, t: Theme, p: &mut Page, body: &str) {
    let mut index = 0;
    for line in body.lines().filter(|x| !x.is_empty()) {
        if line.starts_with('#') {
            p.add(t.heading(line.trim_start_matches('#').trim()));
            continue;
        }
        for part in parts(line) {
            match part {
                Part::Text(text) => p.add(t.label(text.replace("**", "")).selectable(true)),
                Part::Timer(seconds) => {
                    p.add(button(s, t, index, seconds));
                    index += 1
                }
            }
        }
    }
}

fn button(s: &State, t: Theme, index: usize, seconds: u32) -> El {
    let id = id(&s.recipe, index, seconds);
    let running = s.timers.running.contains(&id);
    let name = describe(seconds);
    let (label, job) = if running {
        (format!("Cancel {name} timer"), Job::Cancel)
    } else {
        (format!("Set {name} timer"), Job::Start(seconds))
    };
    let (fill, color) = if running {
        (t.accent, t.paper)
    } else {
        (t.surface, t.accent)
    };
    t.press(label.clone(), move |s| s.timer(job, id))
        .key(format!("timer-{index}"))
        .w_full()
        .min_h(50.)
        .px(14.)
        .center()
        .fill(fill)
        .border(0.5, t.border)
        .child(
            row()
                .center_y()
                .gap(8.)
                .child(icon(&CLOCK, 20.).color(color))
                .child(t.label(label).font(t.font(16., 600.)).color(color)),
        )
}

/// The editor control that writes a timer at the cursor in Instructions.
pub fn insert_control(s: &State, t: Theme, p: &mut Page) {
    p.add(t.form(s, "Timer minutes", false));
    p.add(
        t.link("Add timer to instructions", State::insert_timer)
            .key("insert-timer"),
    );
}

impl State {
    fn insert_timer(&mut self) {
        let Some(seconds) = duration(&format!("{} minutes", self.field("Timer minutes"))) else {
            self.message = "Enter timer minutes, up to 24 hours.".into();
            return;
        };
        let edit = self
            .inputs
            .entry("Instructions".into())
            .or_insert_with(TextEdit::default);
        // Finish the current line first, so a step is never split.
        let caret = edit.range().1;
        let end = edit.text[caret..]
            .find('\n')
            .map_or(edit.text.len(), |i| i + caret);
        let first = edit.text[..end].is_empty() || edit.text[..end].ends_with('\n');
        let last = end == edit.text.len();
        edit.set_caret(end);
        edit.insert(&format!(
            "{}— set {} timer —{}",
            if first { "" } else { "\n" },
            describe(seconds),
            if last { "\n" } else { "" }
        ));
        self.set("Timer minutes", "");
        self.message.clear();
    }

    fn timer(&mut self, job: Job, id: Id) {
        // A refresh can be superseded. A start may be waiting on the permission prompt.
        if matches!(self.timers.pending, Some((Job::Start(_) | Job::Cancel, _))) {
            return;
        }
        let recipe = self
            .data
            .find("recipes", &self.recipe)
            .map(|r| r.str("name").to_owned())
            .unwrap_or_default();
        let link = if self.recipe.starts_with("local-") {
            String::new()
        } else {
            self.recipe.clone()
        };
        match task::spawn_reply("recipe timer", self.wake.clone(), move || {
            native::run(job, id, &recipe, &link)
        }) {
            Ok(reply) => self.timers.pending = Some((job, reply)),
            Err(_) => self.message = "Could not reach the timer.".into(),
        }
    }

    /// Follows timers that finish, or are stopped, outside the app.
    pub fn poll_timers(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some((job, reply)) = &mut self.timers.pending
            && let Some(result) = reply.take()
        {
            let job = *job;
            self.timers.pending = None;
            let (status, running) = result.unwrap_or((Status::Failed, vec![]));
            changed = self.timers.running != running;
            self.timers.running = running;
            if job != Job::Refresh {
                self.message = match status {
                    Status::Done => "",
                    Status::Denied => {
                        "Allow alarms for List to Ladle in iPhone Settings to use timers."
                    }
                    Status::Unsupported => "Timers need an iPhone with iOS 26 or later.",
                    Status::Failed => "Could not change the timer. Try again.",
                }
                .into();
                changed = true;
            }
        }
        if cfg!(target_os = "ios") && self.screen == Screen::Recipe {
            if now >= self.timers.next_check {
                if self.timers.pending.is_none() {
                    self.timer(Job::Refresh, Id::default());
                }
                self.timers.next_check = now + 2.;
            }
            // Only a running timer can change state without a tap.
            if !self.timers.running.is_empty() {
                tx.wake_at(self.timers.next_check)
            }
        }
        changed
    }
}

#[cfg(target_os = "ios")]
mod native {
    use super::{Id, Job, Status};

    const LIMIT: usize = 64;

    /// Blocks on AlarmKit, including its permission prompt. Never call on the main thread.
    #[allow(unsafe_code)]
    pub fn run(job: Job, id: Id, recipe: &str, link: &str) -> (Status, Vec<Id>) {
        unsafe extern "C" {
            fn ladle_start_timer(
                id: *const u8,
                seconds: u32,
                recipe: *const u8,
                recipe_len: usize,
                link: *const u8,
                link_len: usize,
            ) -> i32;
            fn ladle_cancel_timer(id: *const u8) -> i32;
            fn ladle_active_timers(out: *mut u8, limit: usize) -> usize;
        }
        let mut ids = [Id::default(); LIMIT];
        // SAFETY: Timer.swift copies its inputs before returning, reads exactly 16 ID
        // bytes, and writes at most LIMIT 16-byte IDs into the buffer.
        let (code, count) = unsafe {
            let code = match job {
                Job::Start(seconds) => ladle_start_timer(
                    id.as_ptr(),
                    seconds,
                    recipe.as_ptr(),
                    recipe.len(),
                    link.as_ptr(),
                    link.len(),
                ),
                Job::Cancel => ladle_cancel_timer(id.as_ptr()),
                Job::Refresh => 0,
            };
            (code, ladle_active_timers(ids.as_mut_ptr().cast(), LIMIT))
        };
        let status = match code {
            0 => Status::Done,
            1 => Status::Denied,
            2 => Status::Unsupported,
            _ => Status::Failed,
        };
        (status, ids[..count.min(LIMIT)].to_vec())
    }
}

#[cfg(not(target_os = "ios"))]
mod native {
    use super::{Id, Job, Status};
    pub fn run(_: Job, _: Id, _: &str, _: &str) -> (Status, Vec<Id>) {
        (Status::Unsupported, vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Part {
        Part::Text(value.into())
    }

    #[test]
    fn reads_timers_from_instruction_lines() {
        assert_eq!(parts("— set 20 minute timer —"), [Part::Timer(1200)]);
        assert_eq!(
            parts(
                "1. Simmer — Set a 1 hour and 30-minute timer — then rest -- set 45 sec timer --"
            ),
            [
                text("1. Simmer"),
                Part::Timer(5400),
                text("then rest"),
                Part::Timer(45)
            ]
        );
        for line in [
            "Set a 20 minute timer and stir",
            "Rest — set 20 minute timer",
            "— set oven timer —",
            "— set 0 minute timer —",
            "— set 25 hour timer —",
            "— set -5 minute timer",
            "— set NaN minute timer —",
            "Crème brûlée — reset İ timer —",
        ] {
            assert_eq!(parts(line), [text(line)], "{line}");
        }
    }

    #[test]
    fn descriptions_read_back_as_the_same_duration() {
        for seconds in [1, 60, 90, 1200, 5400, 3661, 86400] {
            let line = format!("— set {} timer —", describe(seconds));
            assert_eq!(parts(&line), [Part::Timer(seconds)]);
        }
    }

    #[test]
    fn inserts_after_the_line_being_edited() {
        let mut s = State::default();
        s.set("Instructions", "Boil rice.\nServe.");
        s.inputs.get_mut("Instructions").unwrap().set_caret(4);
        s.set("Timer minutes", "90");
        s.insert_timer();
        assert_eq!(
            s.inputs["Instructions"].text,
            "Boil rice.\n— set 1 hour 30 minute timer —\nServe."
        );
        assert_eq!(s.field("Timer minutes"), "");
        s.set("Timer minutes", "soon");
        s.insert_timer();
        assert!(!s.message.is_empty());
        s.set("Instructions", "");
        s.set("Timer minutes", "5");
        s.insert_timer();
        assert_eq!(s.inputs["Instructions"].text, "— set 5 minute timer —\n");
    }

    #[test]
    fn repeated_timers_have_their_own_stable_ids() {
        assert_eq!(id("r", 0, 60), id("r", 0, 60));
        assert_ne!(id("r", 0, 60), id("r", 1, 60));
        assert_ne!(id("r", 0, 60), id("p", 0, 60));
    }
}
