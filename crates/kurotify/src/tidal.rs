//! TIDAL layout for Kurotify. All tiles, menus and playback use the existing catalog.
use super::*;

pub const SETTINGS: &[appearance::Setting] = &[
    appearance::Setting::switch("quality", "Show audio quality", true),
    appearance::Setting::switch("shortcuts", "Quick picks", true),
];

pub fn palette() -> css::CustomTheme {
    css::CustomTheme {
        bg_top: Some(Color::BLACK),
        bg_bottom: Some(Color::BLACK),
        accent: Some(Color::hex(0xffd34a)),
        text: Some(Color::hex(0xfafafa)),
        muted: Some(Color::hex(0xa6a6a6)),
        faint: Some(Color::hex(0x909090)),
        ink: Some(Color::BLACK),
        panel: Some(Color::hex(0x101010)),
        surface_bg: Some(Color::hex(0x181818)),
        surface_border: Some(Color::white(0.07)),
        button_bg: Some(Color::hex(0x242424)),
        button_hover_bg: Some(Color::hex(0x353535)),
        button_active_bg: Some(Color::WHITE),
        button_active_color: Some(Color::BLACK),
        play_bg: Some(Color::WHITE),
        play_color: Some(Color::BLACK),
        cover_radius: Some(4.),
        button_radius: Some(8.),
        ..Default::default()
    }
}

fn logo(ui: &mut Ui, mid: Vec2) {
    let mut p = ui.painter();
    for offset in [vec2(-10., -5.), vec2(0., -5.), vec2(10., -5.), vec2(0., 5.)] {
        let c = mid + offset;
        for y in -4i32..=4 {
            let r = 4.8 - y.abs() as f32;
            p.line(
                c + vec2(-r, y as f32),
                c + vec2(r, y as f32),
                1.2,
                text_color(),
            );
        }
    }
}

fn quality_color(label: &str) -> Color {
    match label.split(" · ").next().unwrap_or_default() {
        "Ogg Vorbis 320 kbps" => Color::hex(0xffd34a),
        s if s.starts_with("FLAC ") => Color::hex(0x72d6ff),
        _ => Color::hex(0xb0b0b4),
    }
}

fn quality(label: &str) -> Option<String> {
    if let Some(flac) = label.strip_prefix("FLAC ") {
        if flac.contains("bit") {
            return Some(flac.replace(" · ", " "));
        }
    }
    playback::stream_badge(label)
        .or_else(|| playback::stream_name(label))
        .map(str::to_owned)
}

impl Desk {
    pub fn tidal_library(&mut self, ctx: &mut Context, a: Rect, folded: bool, alpha: f32) {
        region(ctx, "tidal-library", a, |ui| {
            ui.opacity = alpha;
            ui.clip = ui.clip.intersect(a);
            let w = a.width();
            let h = a.height();
            ui.painter()
                .fill(sub(a, w - 1., 0., 1., h), 0., Color::white(0.095));
            if folded {
                return self.rail(ui);
            }
            if h < 380. {
                return self.shelf(ui);
            }
            let top = self.download_header(ui, a);
            let home = sub(a, 12., top, 48., 56.);
            logo(ui, home.center());
            if hit(ui, "tidal-home", home, tr("Home")).0.clicked() {
                self.visit(Route::home());
            }
            if icon(
                ui,
                "fold",
                sub(a, w - 52., top + 8., 40., 40.),
                Icon::ChevronLeft,
                tr("Collapse library"),
                false,
            ) {
                self.fold_library(true);
            }
            let mut y = top + if h > 520. { 72. } else { 56. };
            let height = if h > 560. { 48. } else { 40. };
            for (ic, name, route) in [
                (Icon::Music, "Music", Route::home()),
                (Icon::Globe, "Explore", Route::Search(String::new())),
                (Icon::Clock, "Recents", Route::Recents(0)),
                (Icon::Books, "Library", Route::library()),
            ] {
                let b = sub(a, 8., y, w - 28., height);
                let on = match &route {
                    Route::Home(_) => matches!(self.route, Route::Home(_)),
                    Route::Search(_) => matches!(self.route, Route::Search(_) | Route::Genre(_)),
                    Route::Library(_) => matches!(self.route, Route::Library(_)),
                    Route::Recents(_) => matches!(self.route, Route::Recents(_)),
                    _ => false,
                };
                let (r, hv) = hit(ui, name, b, tr(name));
                let fg = if on {
                    text_color()
                } else {
                    muted_color().lerp(text_color(), hv)
                };
                ui.painter()
                    .fill(b, 12., Color::white(if on { 0.145 } else { 0.08 * hv }));
                ui.painter()
                    .icon(b.min + vec2(24., height * 0.5), 20., ic, fg);
                text(
                    ui,
                    sub(b, 48., 0., b.width() - 64., height),
                    tr(name),
                    16.,
                    Weight::Semibold,
                    fg,
                );
                if r.clicked() {
                    self.visit(route);
                }
                y += height;
            }
            y += if h > 520. { 24. } else { 8. };
            let tools = sub(a, 8., y, w - 28., 36.);
            text(
                ui,
                sub(tools, 4., 0., tools.width() - 84., 36.),
                tr("Playlists"),
                15.,
                Weight::Medium,
                muted_color(),
            );
            if icon(
                ui,
                "new-list",
                sub(tools, tools.width() - 72., 0., 36., 36.),
                Icon::Plus,
                tr("Create playlist or folder"),
                false,
            ) {
                self.popup(ui.ctx, crate::menus::Menu::Create);
            }
            self.sort_button(
                ui,
                sub(tools, tools.width() - 36., 4., 32., 28.),
                tr("Sort and view"),
            );
            y += 44.;
            if h > y + 58. {
                self.items(ui, sub(a, 0., y, w - 8., h - y - 52.), false);
            }
            let footer = sub(a, 8., h - 44., w - 28., 40.);
            for (n, (ic, key, route)) in [
                (Icon::Folder, "Local files", Route::Files),
                (Icon::Palette, "Themes", Route::Themes),
                (Icon::Gear, "Settings", Route::Settings),
            ]
            .into_iter()
            .enumerate()
            {
                let dx = footer.width() / 3.;
                let b = sub(footer, dx * n as f32, 0., dx, 40.);
                let (r, hv) = hit(ui, ("shortcut", n), b, tr(key));
                let color = if route == self.route {
                    text_color()
                } else {
                    muted_color().lerp(text_color(), hv)
                };
                ui.painter().icon(b.center(), 18., ic, color);
                if r.hovered {
                    tooltip(ui.ctx, r.id, b, tr(key));
                }
                if r.clicked() {
                    self.visit(route);
                }
            }
        });
    }

    pub fn tidal_nav(&mut self, ctx: &mut Context, a: Rect, shown: f32) {
        region(ctx, "tidal-nav", a, |ui| {
            ui.opacity = shown;
            let w = a.width();
            let mid = a.height() * 0.5;
            let slot = |x, width| sub(a, x, mid - 20., width, 40.);
            let mut x = 0.;
            if w >= 340. {
                self.history_buttons(ui, slot(0., 76.));
                x = 84.;
            }
            if self.v.rail && w > 420. {
                if icon(
                    ui,
                    "home",
                    slot(x, 40.),
                    Icon::Home,
                    tr("Home"),
                    matches!(self.route, Route::Home(_)),
                ) {
                    self.visit(Route::home());
                }
                x += 48.;
            }
            self.me(ui, slot(w - 40., 40.));
            let end = w - 60.;
            let width = (end - x).clamp(80., 320.);
            let search = slot(end - width, width);
            ui.painter()
                .fill(search, Corner::Capsule, Color::white(0.115));
            ui.in_rect("search", search.shrink2(vec2(4., 2.)), |ui| {
                self.search_box(ui, width - 8., tr("Search"))
            });
            if end - width - x > 52.
                && icon(
                    ui,
                    "audio",
                    slot(end - width - 52., 40.),
                    Icon::Sliders,
                    tr("Audio Enhancer"),
                    false,
                )
            {
                self.open_kuro_modal(ui.ctx, crate::kurotify_modals::KuroModal::AudioEnhancer);
            }
            self.v.tidal_facets_in_nav = false;
            if let Route::Home(active) = &self.route {
                let chips: Vec<_> = self
                    .v
                    .chips
                    .iter()
                    .map(|c| (c.id.clone(), tr(&c.label).to_string()))
                    .collect();
                let labels: Vec<_> = chips.iter().map(|c| c.1.as_str()).collect();
                let width_needed = labels
                    .iter()
                    .map(|s| ui.ctx.measure(s, 13.5, Weight::Semibold).x + 36.)
                    .sum::<f32>();
                if active.is_empty() && !chips.is_empty() && width_needed < end - width - x - 80. {
                    self.v.tidal_facets_in_nav = true;
                    let active = chips.iter().position(|c| c.0 == *active).unwrap_or(0);
                    if let Some(n) = ui.in_rect(
                        "browse",
                        sub(a, x + 12., mid - 16., width_needed, 32.),
                        |ui| self.choices(ui, "browse-chips", &labels, active),
                    ) {
                        self.go(Route::Home(chips[n].0.clone()));
                    }
                }
            }
        });
    }

    pub fn tidal_home(&mut self, ui: &mut Ui, data: &HomeData) {
        let w = ui.available_width();
        let Some((first, others)) = data.sections.split_first() else {
            return;
        };
        let shortcuts = self.extra.theme_switch("shortcuts") && first.title.is_empty();
        if shortcuts {
            let count = first.cards.len().min(6);
            let cols = if w >= 760. {
                3
            } else if w >= 440. {
                2
            } else {
                1
            };
            for (i, b) in cells(ui, count, cols, vec2(12., 12.), 72.) {
                let c = &first.cards[i];
                let art = sub(b, 10., 10., 52., 52.);
                let active = self.audio.is_context_active(&c.uri);
                self.card(
                    ui,
                    ("quick", &c.uri, i),
                    b,
                    c,
                    self.card_target(c),
                    (art, false),
                    |d, ui, r, h| {
                        ui.painter().fill(b, 8., Color::white(0.083 + 0.055 * h));
                        d.cover(ui, art, &c.art, false, pages::fallback(c));
                        let subline = i18n::subtitle(&strip_html(&c.subtitle)).to_string();
                        let note = !subline.is_empty()
                            && subline != tr("Playlist")
                            && subline != tr("Artist");
                        let room = b.width() - 88. - 40. * h;
                        text(
                            ui,
                            sub(b, 76., if note { 14. } else { 24. }, room, 24.),
                            item_title(&c.uri, &c.title),
                            15.,
                            Weight::Semibold,
                            if active { accent_color() } else { text_color() },
                        );
                        if note {
                            text(
                                ui,
                                sub(b, 76., 38., room, 20.),
                                &subline,
                                14.,
                                Weight::Regular,
                                muted_color(),
                            );
                        }
                        d.card_play(ui, r.id, sub(b, b.width() - 44., 18., 36., 36.), c, h)
                    },
                );
            }
            ui.space(20.);
        }
        let columns = ((w + self.look.space) / (self.look.card + self.look.space))
            .round()
            .clamp(1., 7.);
        let side = ((w + self.look.space) / columns - self.look.space).clamp(120., 280.);
        let mut strip = |section: &HomeSection| {
            if section.cards.is_empty() {
                return;
            }
            let title = if section.title.is_empty() {
                tr("Recently played")
            } else {
                tr(&section.title)
            };
            self.shelf_strip_to(
                ui,
                title,
                None,
                &section.cards,
                side,
                Route::whole(section).map(|r| (r, section.total)),
            );
            ui.space(20.);
        };
        if !shortcuts {
            strip(first);
        }
        if let Some((next, rest)) = others.split_first() {
            strip(next);
            if shortcuts && first.cards.len() > 6 {
                strip(first);
            }
            for section in rest {
                strip(section);
            }
        } else if shortcuts && first.cards.len() > 6 {
            strip(first);
        }
    }

    pub fn tidal_player(&mut self, ui: &mut Ui, a: Rect, small: bool) {
        let w = a.width();
        if w < 1100. {
            return self.player_bar(ui, a, small);
        }
        ui.painter().fill(a, 16., Color::black(0.28));
        ui.painter().stroke(a, 16., 1., Color::white(0.12));
        let span = (w * 0.38).clamp(360., 680.);
        let start = (w - span) * 0.5;
        let speaking = self.bar_track(
            ui,
            sub(a, 20., 20., 64., 64.),
            sub(a, 100., 28., start - 124., 48.),
        );
        self.transport(ui, vec2(a.center().x, a.top() + 36.), 1.);
        if !speaking {
            self.progress(ui, sub(a, start, 64., span, 32.));
        }
        let mut end = w;
        if self.extra.theme_switch("quality") {
            if let Some(q) = quality(&self.audio.format_label) {
                let width = (ui.ctx.measure(&q, 13., Weight::Semibold).x + 36.).clamp(96., 156.);
                let b = sub(a, w - width - 20., 30., width, 44.);
                let (r, h) = hit(ui, "quality", b, tr("Streaming quality"));
                ui.painter()
                    .fill(b, Corner::Capsule, Color::black(0.75 - 0.15 * h));
                ui.painter()
                    .stroke(b, Corner::Capsule, 1., Color::white(0.12));
                center_snug(ui, b, &q, 13., Weight::Semibold, quality_color(&self.audio.format_label));
                if r.hovered {
                    tooltip(
                        ui.ctx,
                        r.id,
                        b,
                        &playback::localized_format(&self.audio.format_label),
                    );
                }
                if r.clicked() {
                    self.v.settings_query = tr("Streaming quality").into();
                    if self.route != Route::Settings {
                        self.visit(Route::Settings);
                    }
                }
                end -= width + 24.;
            }
        }
        self.bar_tools(
            ui,
            sub(a, 0., 10., end, 84.),
            (end - w + start - 16.).max(0.),
            self.dj_access == Some(true),
        );
    }
}

#[test]
fn tidal_quality_reflects_stream() {
    assert_eq!(quality(""), None);
    assert_eq!(quality_color("Ogg Vorbis 160 kbps · 44.1 kHz"), Color::hex(0xb0b0b4));
    assert_eq!(quality_color("Ogg Vorbis 320 kbps · 44.1 kHz"), Color::hex(0xffd34a));
    for label in ["FLAC 16-bit · 44.1 kHz", "FLAC 24-bit · 96.0 kHz"] {
        assert_eq!(quality_color(label), Color::hex(0x72d6ff));
    }
    assert_eq!(
        quality("FLAC 24-bit · 44.1 kHz").as_deref(),
        Some("24-bit 44.1 kHz")
    );
    assert_eq!(
        quality("Ogg Vorbis 320 kbps"),
        Some(tr("320 kbps").to_owned())
    );
}
