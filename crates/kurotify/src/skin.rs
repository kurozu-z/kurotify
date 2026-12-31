//! The choice between the two versions of the interface, on the first start and in Settings.
use super::*;
use rust_glass::accessibility::Role;

/// A version in a few strokes.
pub(crate) fn preview(ui: &mut Ui, a: Rect, skin: Skin) {
    on_color(ui, |ui| preview_dark(ui, a, skin))
}
fn preview_dark(ui: &mut Ui, a: Rect, skin: Skin) {
    let k = a.width() / 100.;
    let at = |x: f32, y: f32, w: f32, h: f32| sub(a, x * k, y * k, w * k, h * k);
    let line = Color::white(0.32);
    let mut p = ui.painter();
    match skin {
        Skin::Aurora => {
            p.fill(a, 6., Color::hex(0x09131b));
            p.gradient(at(10., 5., 69., 24.), 2., Color::hex(0x112334), Color::hex(0x3c8e81), vec2(0.9, -0.3));
            p.fill(at(14., 15., 25., 2.5), 1., Color::WHITE);
            for i in 0..4 { p.fill(at(10. + i as f32 * 17.5, 33., 15., 13.), 1.5, line); }
            p.fill(at(82., 5., 15., 25.), 2., Color::hex(0x416076));
            p.fill(at(2., 50., 96., 8.), 2., Color::hex(0x183035));
            p.fill(at(28., 51., 43., 0.7), 0.3, Color::hex(0x93ddc1));
        }
        Skin::Tidal => {
            p.fill(a, 6., Color::BLACK);
            p.fill(at(20., 3., 0.4, 44.), 0., line);
            for n in 0..7 { p.fill(at(4., 7. + n as f32 * 5., 12., 1.4), 0.5, line); }
            p.fill(at(68., 3., 26., 4.), Corner::Capsule, Color::white(0.16));
            for n in 0..6 {
                let x = 24. + (n % 3) as f32 * 24.;
                let y = 10. + (n / 3) as f32 * 6.;
                p.fill(at(x, y, 22., 5.), 1., Color::white(0.12));
                p.fill(at(x + 1., y + 1., 3., 3.), 0.5, line);
            }
            p.fill(at(24., 26., 18., 2.), 0.5, Color::WHITE);
            for (i, c) in [0x553780, 0xbc784c, 0x963677, 0x258480, 0xb3443b].into_iter().enumerate() {
                p.fill(at(24. + i as f32 * 14.5, 31., 13., 13.), 1., Color::hex(c));
            }
            p.fill(at(2., 50., 96., 9.), 2., Color::white(0.16));
            p.fill(at(33., 55., 34., 1.), 0.5, line);
            p.fill(at(33., 55., 10., 1.), 0.5, Color::WHITE);
        }
        Skin::Signal => {
            let gold = crate::signal::AMBER;
            p.fill(a, 6., Color::hex(0x191b1e));
            p.fill(at(2., 2., 19., 46.), 2., Color::white(0.055));
            p.fill(at(5., 5., 10., 2.), 0.5, gold);
            for n in 0..7 {
                p.fill(at(5., 11. + n as f32 * 5., 13., 1.4), 0.5, line);
            }
            p.fill(at(25., 3., 29., 3.), 1., line);
            p.gradient(at(25., 9., 72., 23.), 2., Color::hex(0x373635), Color::hex(0x8a5631), vec2(1., 0.));
            p.fill(at(29., 15., 28., 4.), 1., Color::WHITE);
            p.fill(at(29., 23., 13., 4.), 1., gold);
            for i in 0..5 { p.fill(at(25. + i as f32 * 15., 35., 12., 12.), 1., line); }
            p.fill(at(2., 50., 96., 9.), 1., Color::white(0.08));
            p.fill(at(43., 52., 5., 5.), Corner::Capsule, gold);
            p.fill(at(54., 54., 11., 1.), 0.5, gold);
            p.fill(at(65., 54., 12., 1.), 0.5, line);
            p.fill(at(84., 54., 10., 1.), 0.5, line);
        }
        Skin::Mono => {
            let ink = Color::hex(0x21211f);
            p.fill(a, 7., Color::hex(0xefece4));
            p.fill(at(6., 5., 15., 2.4), 0., ink);
            for x in [39., 51., 63.] { p.fill(at(x, 5., 8., 1.5), 0., ink); }
            p.fill(at(6., 10., 88., 0.45), 0., ink);
            p.fill(at(6., 19., 39., 6.), 0., ink);
            p.fill(at(6., 27., 28., 6.), 0., ink);
            p.fill(at(6., 38., 16., 6.), 6., ink);
            p.fill(at(64., 15., 30., 30.), Corner::Capsule, ink);
            p.fill(at(52., 14., 32., 32.), 1., Color::hex(0xe45733));
            p.fill(at(6., 50., 88., 0.5), 0., ink);
            p.fill(at(6., 53., 5., 5.), 1., ink);
            p.fill(at(48., 53., 5., 5.), Corner::Capsule, ink);
        }
        Skin::Spotify => {
            let panel = Color::hex(0x121212);
            p.fill(a, 6., Color::hex(0));
            p.fill(at(40., 2.5, 26., 4.), Corner::Capsule, Color::hex(0x2a2a2a));
            p.fill(at(34., 2.5, 4., 4.), Corner::Capsule, Color::hex(0x2a2a2a));
            p.fill(at(2., 9., 20., 40.), 3., panel);
            p.fill(at(24., 9., 74., 40.), 3., panel);
            p.gradient(at(24., 9., 74., 22.), 3., Color::hex(0x3f6db5), panel, vec2(0., 1.));
            p.fill(at(28., 13., 13., 13.), 2., Color::hex(0x8fb4e8));
            p.fill(at(44., 19., 30., 5.), 2., Color::WHITE);
            p.fill(at(28., 29., 5., 5.), Corner::Capsule, Color::hex(0x1ed760));
            for n in 0..3 {
                p.fill(at(28., 37. + n as f32 * 4., 40., 1.4), 1., line);
            }
            for n in 0..5 {
                p.fill(at(4., 12. + n as f32 * 7., 5., 5.), 1.5, Color::hex(0x3a3a3a));
                p.fill(at(11., 13.8 + n as f32 * 7., 8., 1.4), 1., line);
            }
            p.fill(at(36., 55.5, 28., 1.), 1., line);
            p.fill(at(48., 50.7, 3.6, 3.6), Corner::Capsule, Color::WHITE);
            p.fill(at(3., 51., 6., 6.), 1.5, Color::hex(0x8fb4e8));
        }
        Skin::Apple => {
            p.fill(a, 6., Color::hex(0x1c2a3a));
            p.fill(at(0., 0., 22., 60.), 6., Color::white(0.07));
            for n in 0..6 {
                p.fill(at(4., 11. + n as f32 * 5.6, 2.6, 2.6), 1., apple::BLUE);
                p.fill(at(8.5, 11.6 + n as f32 * 5.6, 9., 1.4), 1., line);
            }
            // Whoever is signed in, at the bottom.
            p.fill(at(3.4, 52.4, 3.8, 3.8), Corner::Capsule, Color::hex(0x568ae0));
            p.fill(at(8.5, 53.6, 9., 1.4), 1., line);
            p.fill(at(27., 7., 18., 18.), 2., Color::hex(0x568ae0));
            p.fill(at(49., 10., 26., 3.), 1., Color::WHITE);
            p.fill(at(49., 15., 18., 2.), 1., line);
            p.fill(at(49., 20., 13., 4.4), Corner::Capsule, Color::WHITE);
            for n in 0..4 {
                p.fill(at(27., 30. + n as f32 * 5., 66., 0.4), 0., line);
                p.fill(at(27., 31.8 + n as f32 * 5., 28., 1.4), 1., line);
            }
            p.fill(at(36., 50., 50., 6.4), Corner::Capsule, Color::hex(0x4a586d));
            p.fill(at(40., 51.8, 2.6, 2.6), Corner::Capsule, Color::WHITE);
        }
        Skin::Glass => {
            let glass = Color::white(0.15);
            p.gradient(a, 6., Color::hex(0x6d55b8), Color::hex(0x1b1a3a), vec2(0.4, 1.));
            p.fill(at(3., 3., 22., 42.), 5., glass);
            p.fill(at(28., 3., 8., 4.), Corner::Capsule, glass);
            p.fill(at(44., 3., 36., 4.), Corner::Capsule, Color::white(0.24));
            p.fill(at(93., 3., 4., 4.), Corner::Capsule, Color::hex(0xe7beff));
            p.fill(at(28., 12., 13., 13.), 3., Color::hex(0xe7beff));
            p.fill(at(44., 14., 28., 4.), 2., Color::WHITE);
            for n in 0..5 {
                if n < 4 {
                    p.fill(at(28., 29. + n as f32 * 4.4, 52., 1.4), 1., line);
                }
                p.fill(at(6., 6. + n as f32 * 7.6, 5., 5.), 1.5, Color::white(0.24));
                p.fill(at(13., 7.8 + n as f32 * 7.6, 9., 1.4), 1., line);
            }
            p.fill(at(3., 48., 94., 9.), 5., Color::white(0.24));
            p.fill(at(4.5, 49.5, 6., 6.), 2., Color::hex(0xe7beff));
            p.fill(at(47.3, 49.8, 5.4, 5.4), Corner::Capsule, Color::WHITE);
            p.fill(at(78., 51.8, 15., 1.4), 1., line);
        }
    }
}
fn grid(w: f32) -> (usize, usize, f32) {
    let cols = if w >= 1260. { 7 } else if w >= 820. { 4 } else { 3 };
    let rows = Skin::ALL.len().div_ceil(cols);
    let width = (w + 16.) / cols as f32 - 16.;
    (cols, rows, width)
}

pub fn cards_height(w: f32) -> f32 {
    let (_, rows, width) = grid(w);
    ((width - 24.) * 0.6 + 122.) * rows as f32 - 16.
}
/// Use a second row on smaller windows, keeping the order of the gallery.
pub fn cards(ui: &mut Ui, a: Rect, on: Option<Skin>) -> Option<Skin> {
    let (cols, rows, w) = grid(a.width());
    let h = (a.height() + 16.) / rows as f32 - 16.;
    let mut picked = None;
    for (n, (skin, name)) in Skin::ALL.into_iter().enumerate() {
        let b = sub(a, (n % cols) as f32 * (w + 16.), (n / cols) as f32 * (h + 16.), w, h);
        let what = match skin {
            Skin::Aurora => tr("Live northern lights, a panoramic cover and a quiet player."),
            Skin::Tidal => tr("Black background, large covers and a floating player."),
            Skin::Signal => tr("Graphite with an amber playhead and featured records."),
            Skin::Mono => tr("Large type, record sleeves and top navigation."),
            Skin::Spotify => tr("Looks like the desktop app. Lightest on the GPU."),
            Skin::Glass => tr("Blurred glass over the artwork."),
            Skin::Apple => tr("Looks like Music on a Mac."),
        };
        let (r, hover) = hit_line(ui, ("skin", n), b, name);
        if let Some(node) = ui.ctx.access_edit(r.id) {
            node.label = format!("{name}. {what}");
            // Nothing is chosen on the first start.
            if on.is_some() {
                node.role = Role::RadioButton;
                node.toggled(on == Some(skin));
            }
        }
        let t = ui.ctx.animate_bool(r.id.with("on"), on == Some(skin), Tuning::SNAP);
        ui.painter().fill(b, 12., Color::white(0.06 + 0.05 * hover));
        ui.painter().stroke(b, 12., 2., accent_color().fade(t.max(hover * 0.5)));
        let caption = if h >= 172. { 104. } else { 56. };
        let pic_w = (w - 24.).min((h - caption).max(12.) / 0.6);
        let pic = sub(b, (w - pic_w) * 0.5, 12., pic_w, pic_w * 0.6);
        preview(ui, pic, skin);
        center_snug(ui, sub(b, 8., pic.height() + 20., w - 16., 24.), name, 16., Weight::Semibold, WHITE);
        let lines = ((h - pic.height() - 54.) / 16.).floor().clamp(0., 3.) as usize;
        if lines >= 2 {
            let l = clamp(ui, what, 13., Weight::Regular, w - 28., lines);
            ui.painter().text(vec2(b.left() + 14., pic.bottom() + 34.), &l, muted_color());
        }
        if r.clicked() {
            picked = Some(skin)
        }
    }
    picked
}
/// The first thing a new listener sees.
pub fn choose(ctx: &mut Context) -> Option<Skin> {
    let s = ctx.screen;
    let w = (s.width() - 64.).min(1160.);
    let h = cards_height(w).min(s.height() - 132.);
    let area = Rect::from_center_size(s.center(), vec2(w, h + 104.));
    region(ctx, "choose-skin", area, |ui| {
        let (title, note) = (tr("How should Kurotify look?"), tr("You can switch at any time on the Themes page."));
        let (a, b) = (sub(area, 0., 0., w, 44.), sub(area, 0., 48., w, 24.));
        mark_heading(ui, a, title);
        center_snug(ui, a, title, 32., Weight::Bold, WHITE);
        if let Some(n) = ui.access(ui.make_id("note"), Role::Label, b) {
            n.label(note);
        }
        center_snug(ui, b, note, 15., Weight::Regular, MUTED);
        cards(ui, sub(area, 0., 104., w, h), None)
    })
}
/// Remembers the choice of somebody who has not signed in yet. Afterwards [`Desk::save`] does.
pub fn store(skin: Skin) {
    store_to(&user_data::data_dir().join("interface.json"), skin)
}

fn store_to(path: &std::path::Path, skin: Skin) {
    let old = user_data::read_settings(path);
    let mut all = old.as_ref().and_then(|b| serde_json::from_slice::<serde_json::Map<_, _>>(b).ok()).unwrap_or_else(|| {
        // What cannot be read is kept, like [`Desk::new`] does.
        if old.is_some() {
            let _ = std::fs::copy(path, path.with_extension("json.bak"));
        }
        Default::default()
    });
    all.insert("skin".into(), serde_json::json!(skin));
    let _ = user_data::write_settings(path, serde_json::Value::Object(all).to_string().as_bytes());
}

impl Desk {
    pub fn set_skin(&mut self, ctx: &mut Context, skin: Skin) {
        self.use_theme_named(ctx, themes::official(skin))
    }
    pub fn show_skin(&mut self, ctx: &mut Context, skin: Skin) {
        if skin == Skin::Aurora && self.extra.skin != Some(skin) && ctx.screen.width() >= 1024. && self.v.pane == Pane::None {
            self.v.pane = Pane::Details;
        }
        self.extra.skin = Some(skin);
        css::set_skin(skin);
        css::set_colors(self.extra.palette().copied().unwrap_or_default());
        fonts(ctx, skin);
        self.look = Look::of(skin);
        self.look.apply(ctx);
        if apple::Place::of(&self.route).is_some() {
            // Only that version has these pages.
            self.switch(Route::home())
        }
        // Only one of the two keeps blurred covers.
        self.art.clear(ctx);
        ctx.close_popups();
        // The page this was chosen on would vanish under them.
        if self.v.pane == Pane::Lyrics {
            self.v.pane = Pane::None
        }
        ctx.request_repaint()
    }
}

#[test]
fn a_choice_before_signing_in_keeps_the_other_settings() {
    let dir = std::env::temp_dir().join(format!("kurotify-skin-test-{}", std::process::id()));
    let path = dir.join("interface.json");
    let _ = std::fs::remove_dir_all(&dir);
    let read = || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path).unwrap()).unwrap();

    store_to(&path, Skin::Glass);
    assert_eq!(read(), serde_json::json!({ "skin": Skin::Glass }));
    std::fs::write(&path, r#"{ "zoom": 1, "of a later version": [2] }"#).unwrap();
    store_to(&path, Skin::Spotify);
    assert_eq!(read(), serde_json::json!({ "skin": Skin::Spotify, "zoom": 1, "of a later version": [2] }));
    let extra: Extras = serde_json::from_value(read()).unwrap();
    assert_eq!((extra.skin, extra.zoom, extra.lyric_size), (Some(Skin::Spotify), 1, 1));
    assert_eq!(serde_json::from_str::<Extras>("{}").unwrap().skin, None, "older settings ask once");

    std::fs::write(&path, "{ damaged").unwrap();
    store_to(&path, Skin::Glass);
    assert_eq!(std::fs::read(path.with_extension("json.bak")).unwrap(), b"{ damaged");
    let _ = std::fs::remove_dir_all(&dir);
}
