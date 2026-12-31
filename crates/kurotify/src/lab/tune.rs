//! Runtime controls for the values that are easier to feel than to guess.
//!
//! Ctrl+Shift+T opens the window. "Copy values" puts every changed value on the clipboard as
//! JSON: hand that to whoever writes the final numbers into [`Look`], or start with it again
//! through `KUROTIFY_TUNE='{"blur":20.0}'`.
use super::*;

/// State of the tuner.
pub struct Lab {
    open: bool,
    /// Speed of every spring. 2 is twice as fast.
    speed: f32,
    #[cfg(windows)]
    native_smoke: NativeSmoke,
    #[cfg(windows)]
    tune_smoke: Option<TuneSmoke>,
}
impl Default for Lab {
    fn default() -> Self {
        Self { open: false, speed: 1.,
            #[cfg(windows)]
            native_smoke: NativeSmoke::Idle,
            #[cfg(windows)]
            tune_smoke: Some(TuneSmoke::Idle),
        }
    }
}
/// Label, JSON key, field, range, step.
type Slot = (&'static str, &'static str, fn(&mut Look) -> &mut f32, std::ops::RangeInclusive<f32>, f32);
const SLIDERS: [Slot; 8] = [
    ("Glass blur", "blur", |t| &mut t.blur, 0.0..=48.0, 1.),
    ("Glass tint", "tint", |t| &mut t.tint, 0.0..=1.0, 0.01),
    ("Backdrop light", "light", |t| &mut t.light, 30.0..=160.0, 1.),
    ("Corner radius", "radius", |t| &mut t.radius, 8.0..=40.0, 1.),
    ("Margins", "gap", |t| &mut t.gap, 4.0..=28.0, 1.),
    ("Panel width", "side", |t| &mut t.side, 240.0..=420.0, 2.),
    ("Row height", "row", |t| &mut t.row, 38.0..=64.0, 1.),
    ("Cover size", "card", |t| &mut t.card, 120.0..=260.0, 2.),
];
/// Only what differs from the defaults, so the text says what was decided.
fn changes(mut look: Look, speed: f32) -> String {
    let mut usual = Look::default();
    let mut out: Vec<String> = Vec::new();
    if (speed - 1.).abs() > 1e-4 {
        out.push(format!("\"speed\":{speed:.2}"))
    }
    for (_, key, field, ..) in SLIDERS {
        let value = *field(&mut look);
        if (value - *field(&mut usual)).abs() > 1e-4 {
            out.push(format!("\"{key}\":{value:.2}"))
        }
    }
    format!("{{{}}}", out.join(","))
}
/// The values of `KUROTIFY_TUNE`, for a build that starts with a decision already made.
pub fn look() -> Look {
    std::env::var("KUROTIFY_TUNE").ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, step: f32) {
    let a = row(ui, 30.);
    text(ui, sub(a, 2., 0., 104., 30.), label, 12.5, Weight::Medium, WHITE);
    right(ui, sub(a, a.width() - 40., 0., 38., 30.), &format!("{}", (*value * 100.).round() / 100.), 12.5, Weight::Medium, MUTED);
    let r = ui.in_rect(label, sub(a, 108., 1., a.width() - 152., 28.), |ui| {
        ui.add(Slider::new(value, range).step(step).scale(0.55).width(ui.available_width()))
    });
    ui.ctx.access_label(r.id, label)
}
impl Desk {
    /// Runs before anything else in a frame: the shortcut of the tuner, and its speed.
    pub fn lab_keys(&mut self, ctx: &mut Context) {
        #[cfg(windows)]
        self.native_profile_smoke(ctx);
        #[cfg(windows)]
        self.tunemymusic_smoke(ctx);
        let mut flip = false;
        let shift = ctx.input.modifiers.shift;
        ctx.input.keys.retain(|(key, m)| {
            let ours = m.command && shift && *key == Key::Char('t');
            flip |= ours;
            !ours
        });
        self.lab.open ^= flip;
        ctx.dt *= self.lab.speed
    }
    pub fn tuner(&mut self, ctx: &mut Context) {
        let (lab, look) = (&mut self.lab, &mut self.look);
        rust_glass::prelude::Window::new("Tuner").pos(vec2(ctx.screen.right() - 318., 60.)).width(300.).open(&mut lab.open).show(ctx, |ui| {
            ui.spacing = 4.;
            slider(ui, "Motion speed", &mut lab.speed, 0.25..=2.0, 0.05);
            for (label, _, field, range, step) in SLIDERS {
                slider(ui, label, field(look), range, step)
            }
            ui.space(4.);
            let a = row(ui, 34.);
            let half = (a.width() - 8.) * 0.5;
            if pill(ui, "copy", sub(a, 0., 0., half, 34.), "Copy values", None, true) {
                let text = changes(*look, lab.speed);
                ui.ctx.copy_text(text.clone());
                ui.ctx.toast(Some(Icon::Copy), text)
            }
            if pill(ui, "reset", sub(a, half + 8., 0., half, 34.), "Reset", None, false) {
                *look = Look::default();
                lab.speed = 1.
            }
        })
    }
}

#[test]
fn copied_values_name_what_changed_and_load_again() {
    let look = Look { blur: 20., row: 44., ..Default::default() };
    let text = changes(look, 1.5);
    assert_eq!(text, r#"{"speed":1.50,"blur":20.00,"row":44.00}"#);
    assert_eq!(serde_json::from_str::<Look>(&text).unwrap(), look);
    assert_eq!(changes(Look::default(), 1.), "{}");
}


// Opt-in, fixture-only real-window smoke. It uses the production native child
// and receiver, but never starts Spotify matching or saves to any account.
#[cfg(windows)]
enum NativeSmoke {
    Idle,
    Pending { out: std::path::PathBuf, started: std::time::Instant,
              reference: Vec<(String, String)> },
    Finished,
}
#[cfg(windows)]
impl Desk {
    fn native_profile_smoke(&mut self, ctx: &mut Context) {
        let state = std::mem::replace(&mut self.lab.native_smoke, NativeSmoke::Finished);
        match state {
            NativeSmoke::Idle => {
                let (Some(target), Some(output), Some(path)) = (
                    std::env::var("KUROTIFY_NATIVE_PROFILE_SMOKE_URL").ok(),
                    std::env::var_os("KUROTIFY_NATIVE_PROFILE_SMOKE_OUT"),
                    std::env::var_os("KUROTIFY_PROFILE_SNAPSHOT_TEST_FILE"),
                ) else { return; };
                // Guard against ever running against a user's real Spotify session.
                if !super::fixture::active()
                    || std::env::var("SPOTIFY_ACCESS_TOKEN").as_deref() != Ok("fixture")
                    || std::env::var("KUROTIFY_NATIVE_PROFILE_SMOKE_ENABLE").as_deref() != Ok("1")
                { return; }
                let out = std::path::PathBuf::from(output);
                let reference = std::fs::read_to_string(path).ok().and_then(|raw| {
                    let mut rows = raw.trim_start_matches('\u{feff}').lines().filter(|s| !s.trim().is_empty());
                    if rows.next()? != "artist\ttitle" { return None; }
                    rows.map(|row| row.split_once('\t').map(|(a,t)| (a.to_owned(),t.to_owned())))
                        .collect::<Option<Vec<_>>>()
                });
                let Some(reference) = reference.filter(|r| !r.is_empty()) else {
                    Self::finish_native_smoke(ctx, &out, serde_json::json!({"status":"fixture-invalid"}));
                    return;
                };
                self.v.restore = None;
                self.v.pane = Pane::None;
                self.go(Route::Files);
                self.v.files_tab = 2;
                if let Err(e) = self.transfer.lab_seed_native_preview(&target) {
                    Self::finish_native_smoke(ctx, &out, serde_json::json!({"status":"start-failed","error":e}));
                    return;
                }
                self.lab.native_smoke = NativeSmoke::Pending {
                    out, started: std::time::Instant::now(), reference,
                };
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            NativeSmoke::Pending { out, started, reference } => {
                match self.transfer.lab_native_preview_status() {
                    Some(Ok(mut actual)) => {
                        let mut expected = reference;
                        let count = actual.len();
                        let expected_count = expected.len();
                        let in_order = actual == expected;
                        actual.sort(); expected.sort();
                        let equal = actual == expected;
                        Self::finish_native_smoke(ctx,&out,serde_json::json!({
                            "status": if equal { "ok" } else { "metadata-mismatch" },
                            "count": count, "expected": expected_count, "exact_match":equal,
                            "same_order": in_order,
                        }));
                    }
                    Some(Err(e)) => Self::finish_native_smoke(ctx,&out,serde_json::json!({"status":"capture-failed","error":e})),
                    None if started.elapsed() > std::time::Duration::from_secs(180) =>
                        Self::finish_native_smoke(ctx,&out,serde_json::json!({"status":"timeout"})),
                    None => {
                        self.lab.native_smoke = NativeSmoke::Pending { out,started,reference };
                        ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    }
                }
            }
            NativeSmoke::Finished => {}
        }
    }
    fn finish_native_smoke(ctx:&mut Context,out:&std::path::Path,value:serde_json::Value) {
        // Only counts and status are recorded, not private track preferences.
        let _ = std::fs::write(out,value.to_string());
        ctx.host_commands.push(rust_glass::context::HostCommand::Close);
    }
}


// An explicit lab-only real-window check of open/close/reopen. No script is
// injected into TuneMyMusic. No field is read from the page, and no account is
// signed in: the ready flag comes solely from the native page-load event.
#[cfg(windows)]
enum TuneSmoke {
    Idle,
    Running {
        out: std::path::PathBuf,
        started: std::time::Instant,
        phase: usize,
        first: u64,
        second: u64,
    },
}
#[cfg(windows)]
impl Desk {
    fn tunemymusic_smoke(&mut self, ctx: &mut Context) {
        let Some(state) = self.lab.tune_smoke.take() else { return; };
        let (out,started,mut phase,mut first,mut second) = match state {
            TuneSmoke::Idle => {
                let Some(out) = std::env::var_os("KUROTIFY_TUNEMYMUSIC_SMOKE_OUT") else { return; };
                if !super::fixture::active()
                    || std::env::var("SPOTIFY_ACCESS_TOKEN").as_deref() != Ok("fixture")
                    || std::env::var("KUROTIFY_TUNEMYMUSIC_SMOKE_ENABLE").as_deref() != Ok("1")
                    || std::env::var("KUROTIFY_NATIVE_PROFILE_SMOKE_ENABLE").as_deref() == Ok("1")
                { return; }
                self.v.restore = None;
                self.v.pane = Pane::None;
                self.go(Route::Files);
                self.v.files_tab = 2;
                (std::path::PathBuf::from(out), std::time::Instant::now(), 0, 0, 0)
            }
            TuneSmoke::Running { out,started,phase,first,second } => (out,started,phase,first,second),
        };
        let state = self.transfer.lab_tunemymusic_state();
        match (phase,state) {
            (0,Some((true,generation))) => {
                first=generation;
                self.v.files_tab=0;
                phase=1;
            }
            (1,None) => {
                self.v.files_tab=2;
                phase=2;
            }
            (2,Some((true,generation))) => {
                second=generation;
                self.v.files_tab=0;
                phase=3;
            }
            (3,None) => {
                Self::finish_native_smoke(ctx,&out,serde_json::json!({
                    "status": if second!=first {"ok"} else {"session-reused"},
                    "first_loaded":true,"first_closed":true,
                    "second_loaded":true,"second_closed":true,"new_session":second!=first
                }));
                return;
            }
            _ => {}
        }
        if started.elapsed() > std::time::Duration::from_secs(120) {
            self.v.files_tab=0;
            Self::finish_native_smoke(ctx,&out,serde_json::json!({"status":"timeout","phase":phase}));
            return;
        }
        self.lab.tune_smoke=Some(TuneSmoke::Running {out,started,phase,first,second});
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}
