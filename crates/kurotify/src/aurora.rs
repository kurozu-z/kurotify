//! Aurora: a polar night behind the catalog, an icon rail and an edge-lit transport.
use super::*;

pub const SCENE: &str = "bundled:aurora/polar-night.jpg";
pub const SKY: &str = "bundled:aurora/sky-redgreen-base.jpg";
pub const SCENE_STATE: &str = "aurora-curtain-ready";
pub const CLOCK: &str = "aurora-curtain-clock";
pub const PERIOD: f64 = 24.;
const INK: Color = Color::hex(0x08141b);
const ICE: Color = Color::hex(0x9de3c7);
pub const SETTINGS: &[appearance::Setting] = &[
    appearance::Setting::switch("panorama", "Polar panorama", true),
    appearance::Setting::switch("motion", "Animated northern lights", true),
    appearance::Setting::choice(
        "details-backdrop",
        "Details background",
        &["Northern lights", "Artwork"],
    ),
    appearance::Setting::switch("library", "Expanded library", false),
];

pub fn palette() -> css::CustomTheme {
    css::CustomTheme {
        bg_top: Some(Color::hex(0x101b24)),
        bg_bottom: Some(Color::hex(0x080f16)),
        accent: Some(ICE),
        text: Some(Color::hex(0xf0f4f1)),
        muted: Some(Color::hex(0xaabbbd)),
        faint: Some(Color::hex(0x98aaae)),
        ink: Some(INK),
        panel: Some(Color::hex(0x132027)),
        surface_bg: Some(Color::hex(0x14232b)),
        surface_border: Some(Color::white(0.07)),
        button_bg: Some(Color::hex(0x1e3038)),
        button_hover_bg: Some(Color::hex(0x2e454c)),
        button_active_color: Some(INK),
        play_color: Some(INK),
        cover_radius: Some(6.),
        button_radius: Some(8.),
        ..Default::default()
    }
}

fn picture(url: &str) -> ImageSet {
    ImageSet {
        sources: vec![kurotify_core::catalog::ImageSource {
            url: url.into(),
            width: Some(1920),
            height: Some(640),
        }],
    }
}

fn landscape() -> &'static ImageSet {
    static ART: std::sync::OnceLock<ImageSet> = std::sync::OnceLock::new();
    ART.get_or_init(|| picture(SCENE))
}

fn stars() -> &'static ImageSet {
    static BASE: std::sync::OnceLock<ImageSet> = std::sync::OnceLock::new();
    BASE.get_or_init(|| picture(SKY))
}

impl Desk {
    pub fn aurora_background(&mut self, ctx: &mut Context) {
        let a = ctx.screen;
        let theme = css::active();
        ctx.background().gradient(
            a,
            0.,
            theme.bg_top.unwrap_or(INK),
            theme.bg_bottom.unwrap_or(INK),
            vec2(0., 1.),
        );
        ctx.set(Id::new(SCENE_STATE), false);
        if self.draw_custom_wall(ctx)
            || !self.extra.theme_switch("motion")
            || ctx.theme.reduce_motion
            || ctx.quality == Quality::Low
            || ctx.software_renderer()
        {
            return;
        }

        let side = a.width().max(a.height());
        let Some((base, base_alpha, aspect)) = self.photo_ready(ctx, stars(), side) else {
            return;
        };
        ctx.set(Id::new(SCENE_STATE), true);
        let uv = ui_kit::fill_uv(aspect, a);
        let uv = rect(
            (1. - uv.width()) * 0.94,
            (1. - uv.height()) * 0.57,
            uv.width(),
            uv.height(),
        );
        ctx.background()
            .image(a, 0., base, uv, Color::white(base_alpha));

        // The clock stops when unfocused and resumes without jumping. No frame loop
        // is requested for those windows, or when the scene is unavailable/disabled.
        let key = Id::new(CLOCK);
        let (mut elapsed, last, moving): (f64, f64, bool) = ctx.get(key);
        let focused = ctx.input.focused;
        let now = ctx.time;
        if focused && moving && (0. ..=0.4).contains(&(now - last)) {
            elapsed = (elapsed + now - last).rem_euclid(PERIOD);
        }
        ctx.set(key, (elapsed, now, focused));
        if focused {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        let phase = (elapsed / PERIOD) as f32 * std::f32::consts::TAU;
        // The computed light field fades into the dark lower sky.
        let end = uv.bottom().min(0.97);
        if end > uv.top() {
            let visible = (end - uv.top()) / uv.height();
            let b = rect(a.left(), a.top(), a.width(), a.height() * visible);
            let coords = rect(uv.left(), uv.top(), uv.width(), end - uv.top());
            ctx.background().aurora_field(b, coords, base_alpha, phase);
        }

        // Temper the light behind text, while the scene stays continuous under the UI.
        ctx.background()
            .gradient(a, 0., INK.fade(0.48), INK.fade(0.055), vec2(1., 0.));
        ctx.background()
            .gradient(a, 0., INK.fade(0.035), INK.fade(0.36), vec2(0., 1.));
    }

    pub fn aurora_library(&mut self, ctx: &mut Context, a: Rect, folded: bool, alpha: f32) {
        region(ctx, "aurora-rail", a, |ui| {
            ui.opacity = alpha;
            ui.clip = ui.clip.intersect(a);
            ui.painter().fill(
                sub(a, a.width() - 1., 8., 1., a.height() - 16.),
                0.,
                Color::white(0.07),
            );
            if !folded {
                let home = sub(a, 8., 5., (a.width() - 67.).max(1.), 40.);
                let selected = matches!(self.route, Route::Home(_));
                let (r, hover) = hit(ui, "aurora-home-nav", home, tr("Home"));
                ui.painter().fill(
                    home,
                    9.,
                    accent_color().fade(if selected { 0.12 } else { 0.06 * hover }),
                );
                let fg = if selected {
                    accent_color()
                } else {
                    muted_color().lerp(text_color(), hover)
                };
                ui.painter()
                    .icon(home.min + vec2(20., 20.), 18., Icon::Home, fg);
                text(
                    ui,
                    sub(home, 39., 0., (home.width() - 44.).max(1.), 40.),
                    tr("Home"),
                    14.,
                    Weight::Semibold,
                    fg,
                );
                if r.clicked() {
                    self.visit(Route::home());
                }
                if icon(
                    ui,
                    "fold-aurora",
                    sub(a, a.width() - 50., 5., 40., 40.),
                    Icon::ChevronLeft,
                    tr("Collapse library"),
                    false,
                ) {
                    self.fold_library(true);
                }
                ui.in_rect(
                    "expanded-shelf",
                    sub(a, 0., 48., a.width(), (a.height() - 48.).max(1.)),
                    |ui| self.shelf(ui),
                );
                return;
            }
            let x = a.center().x - 20.;
            let slot = |y| rect(x, a.top() + y, 40., 40.);
            let symbol = slot(3.);
            let mut p = ui.painter();
            let mid = symbol.center();
            // One flowing, continuous mark. Smooth tangents and rounded strokes,
            // closer to a sound ribbon than a heart monitor.
            let mut prev = mid + vec2(-15., 1.5);
            for points in [
                [
                    vec2(-15., 1.5),
                    vec2(-10., 1.5),
                    vec2(-10., -8.),
                    vec2(-5., -8.),
                ],
                [vec2(-5., -8.), vec2(0., -8.), vec2(0.8, 8.), vec2(5.8, 8.)],
                [
                    vec2(5.8, 8.),
                    vec2(10.8, 8.),
                    vec2(10.4, -1.5),
                    vec2(15., -1.5),
                ],
            ] {
                for i in 1..=12 {
                    let t = i as f32 / 12.;
                    let u = 1. - t;
                    let q = mid
                        + points[0] * (u * u * u)
                        + points[1] * (3. * u * u * t)
                        + points[2] * (3. * u * t * t)
                        + points[3] * (t * t * t);
                    p.line(prev, q, 2.8, accent_color());
                    prev = q;
                }
            }
            drop(p);
            let expand = hit(ui, "expand", symbol, tr("Expand library")).0;
            if expand.hovered {
                tooltip(ui.ctx, expand.id, symbol, tr("Expand library"));
            }
            if expand.clicked() {
                self.fold_library(false);
            }
            let mut y = 64.;
            for (ic, label, dest, selected) in [
                (
                    Icon::Home,
                    "Home",
                    Route::home(),
                    matches!(self.route, Route::Home(_)),
                ),
                (
                    Icon::Search,
                    "Search",
                    Route::Search(String::new()),
                    matches!(self.route, Route::Search(_)),
                ),
                (
                    Icon::Books,
                    "Library",
                    Route::library(),
                    matches!(self.route, Route::Library(_)),
                ),
                (
                    Icon::Clock,
                    "Recents",
                    Route::Recents(0),
                    matches!(self.route, Route::Recents(_)),
                ),
                (
                    Icon::Folder,
                    "Local files",
                    Route::Files,
                    self.route == Route::Files,
                ),
            ] {
                if y + 40. > a.height() - 92. {
                    break;
                }
                if icon(ui, label, slot(y), ic, tr(label), selected) {
                    self.visit(dest);
                }
                y += 46.;
            }
            for (y, ic, label, dest) in [
                (a.height() - 92., Icon::Palette, "Themes", Route::Themes),
                (a.height() - 46., Icon::Gear, "Settings", Route::Settings),
            ] {
                if y >= 45. && icon(ui, label, slot(y), ic, tr(label), self.route == dest) {
                    self.visit(dest);
                }
            }
        })
    }

    pub fn aurora_nav(&mut self, ctx: &mut Context, a: Rect, alpha: f32) {
        region(ctx, "aurora-nav", a, |ui| {
            ui.opacity = alpha;
            let y = (a.height() - 38.) / 2.;
            let w = a.width();
            let start = if w >= 420. {
                self.history_buttons(ui, sub(a, 0., y, 70., 38.));
                85.
            } else {
                0.
            };
            let end = (w - 98.).max(20.);
            let width = (end - start).clamp(20., 310.);
            if w >= 250. {
                let box_ = sub(a, start, y, width, 38.);
                ui.painter().fill(box_, 12., Color::white(0.038));
                ui.in_rect("search", box_.shrink2(vec2(2., 1.)), |ui| {
                    self.search_box(ui, width - 4., tr("Search"))
                });
            }
            if w >= 120.
                && icon(
                    ui,
                    "details",
                    sub(a, w - 88., y, 38., 38.),
                    Icon::TrackDetails,
                    tr("Song details"),
                    self.v.pane == Pane::Details,
                )
            {
                self.flip(Pane::Details);
            }
            self.me(ui, sub(a, w - 40., y, 40., 38.));
        })
    }

    fn aurora_hero(&mut self, ui: &mut Ui, data: &HomeData) {
        let w = ui.available_width();
        let Some(c) = data.sections.iter().flat_map(|s| &s.cards).find(|c| {
            matches!(c.kind, EntityKind::Playlist | EntityKind::Album) && !c.art.sources.is_empty()
        }) else {
            return;
        };
        let compact = w < 480. || ui.ctx.screen.height() < 620.;
        let h = if compact {
            172.
        } else {
            (w * 0.245).clamp(204., 265.)
        };
        let a = row(ui, h);
        let r = self.look.radius;
        // The featured record stays in its original static landscape frame, independent
        // of the moving, terrain-free sky that fills the rest of the app.
        ui.painter().fill(a, r, INK);
        if let Some((img, alpha, aspect)) = self.photo_ready(ui.ctx, landscape(), w) {
            let uv = ui_kit::fill_uv(aspect, a);
            let focus = rect(
                (1. - uv.width()) * 0.69,
                (1. - uv.height()) * 0.5,
                uv.width(),
                uv.height(),
            );
            ui.painter().image(a, r, img, focus, Color::white(alpha));
        }
        let shade = sub(a, 0., 0., w * 0.77, h);
        ui.painter()
            .gradient(shade, r, Color::black(0.63), Color::black(0.), vec2(1., 0.));
        ui.painter().stroke(a, r, 1., Color::white(0.11));
        let x = if compact { 20. } else { 32. };
        let span = (w * 0.61).max((w - 2. * x).min(264.)).min(w - 2. * x);
        let kind = if c.kind == EntityKind::Album {
            tr("Album")
        } else {
            tr("Playlist")
        };
        let tag = sub(a, x, x - 3., span, 18.);
        ui.painter()
            .line(tag.min + vec2(0., 9.), tag.min + vec2(19., 9.), 1.4, ICE);
        text(
            ui,
            sub(tag, 27., 0., span - 27., 18.),
            kind,
            13.,
            Weight::Medium,
            Color::white(0.9),
        );
        let title = sub(a, x, x + 19., span, (h - 2. * x - 59.).max(30.));
        let mut size = if compact {
            34.
        } else {
            (w * 0.046).clamp(38., 56.)
        };
        let layout = loop {
            let l = clamp(ui, &c.title, size, Weight::Semibold, span, 2);
            if l.size.y <= title.height() || size <= 22. {
                break l;
            }
            size -= 2.;
        };
        ui.painter().text(title.min, &layout, Color::WHITE);
        mark_heading(ui, title, &c.title);
        if hit(ui, "featured-record", title, &c.title).0.clicked() {
            self.choose(ui.ctx, c, false);
        }
        let paused = self.audio.is_context_active(&c.uri) && self.audio.is_on();
        let label = if paused { tr("Pause") } else { tr("Play") };
        let btn = sub(
            a,
            x,
            h - x - 37.,
            (ui.ctx.measure(label, 14., Weight::Semibold).x + 56.).min(span),
            37.,
        );
        let (resp, hv) = hit(ui, "featured-play", btn, label);
        ui.painter().fill(
            btn,
            Corner::Capsule,
            accent_color().lerp(Color::WHITE, 0.13 * hv),
        );
        let ink = css::active().play_color.unwrap_or(INK);
        ui.painter().icon(
            btn.min + vec2(20., 18.5),
            14.,
            if paused { Icon::Pause } else { Icon::Play },
            ink,
        );
        center(
            ui,
            sub(btn, 29., 0., btn.width() - 44., 37.),
            label,
            14.,
            Weight::Semibold,
            ink,
        );
        if resp.clicked() {
            self.choose(ui.ctx, c, true);
        }
        ui.space(14.);
    }

    pub fn aurora_home(
        &mut self,
        ui: &mut Ui,
        data: &HomeData,
        labels: &[&str],
        active: usize,
        main: bool,
    ) -> Option<usize> {
        if main && self.extra.theme_switch("panorama") {
            self.aurora_hero(ui, data);
        }
        let picked = self.choices(ui, "aurora-facets", labels, active);
        for s in data.sections.iter().filter(|s| !s.cards.is_empty()) {
            let label = if s.title.is_empty() {
                tr("Recently played")
            } else {
                tr(&s.title)
            };
            let next = Route::whole(s).map(|r| (r, s.total));
            if !s.title.is_empty() {
                self.home_strip(ui, label, &s.cards, next);
                continue;
            }
            ui.space(19.);
            let heading = row(ui, 32.);
            let title = sub(heading, 0., 0., (heading.width() - 44.).max(40.), 32.);
            mark_heading(ui, title, label);
            text(ui, title, label, section_size(), Weight::Bold, text_color());
            if icon(
                ui,
                "recent-all",
                sub(heading, heading.width() - 34., 0., 32., 32.),
                Icon::ChevronRight,
                tr("Show all"),
                false,
            ) {
                self.open_cards_page(ui.ctx, label, None, &s.cards, next.map(|n| n.0), None);
            }
            ui.space(8.);
            let w = ui.available_width();
            let cols = if w > 900. {
                4
            } else if w > 610. {
                3
            } else if w > 360. {
                2
            } else {
                1
            };
            // Two short rows; the section arrow opens the complete catalog shelf.
            for (i, b) in cells(ui, s.cards.len().min(cols * 2), cols, vec2(9., 7.), 46.) {
                let c = &s.cards[i];
                let art = sub(b, 3., 3., 40., 40.);
                self.card(
                    ui,
                    ("rec", &c.uri, i),
                    b,
                    c,
                    self.card_target(c),
                    (art, false),
                    |d, ui, r, h| {
                        ui.painter().fill(b, 7., INK.fade(0.74));
                        ui.painter().fill(b, 7., Color::white(0.060 + 0.068 * h));
                        d.cover(ui, art, &c.art, false, pages::fallback(c));
                        text(
                            ui,
                            sub(b, 51., 0., (b.width() - 57. - 26. * h).max(12.), 46.),
                            item_title(&c.uri, &c.title),
                            14.,
                            Weight::Semibold,
                            text_color(),
                        );
                        d.card_play(ui, r.id, sub(b, b.width() - 35., 8., 30., 30.), c, h)
                    },
                );
            }
        }
        picked
    }

    pub fn aurora_details_backdrop(&mut self, ui: &mut Ui, a: Rect) {
        let r = self.look.radius;
        let base = css::active().surface_bg.unwrap_or(Color::hex(0x14232b));
        let accessible = ui.ctx.theme.increase_contrast;
        let use_art = self.extra.theme_choice("details-backdrop") == "Artwork";

        if !use_art {
            let live = ui.ctx.get::<bool>(Id::new(SCENE_STATE))
                && !accessible
                && !ui.ctx.theme.reduce_transparency;
            let faded_sky = if !live && !accessible {
                self.art.blurred_in(ui.ctx, landscape())
            } else {
                None
            };
            let mut p = ui.painter();
            // Look through to the same moving aurora, with a much denser scrim than
            // the catalog. This does not issue a second procedural sky draw or a
            // new art request. The foreground artwork is always drawn above it.
            let top = Color::hex(0x112b30);
            let bottom = Color::hex(0x0b161e);
            if live {
                p.gradient(a, r, top.fade(0.54), bottom.fade(0.84), vec2(0.08, 1.));
            } else {
                // Quiet thematic wash when animation or transparency is disabled.
                p.gradient(a, r, base.lerp(top, 0.65), bottom, vec2(0.12, 1.));
                if !accessible {
                    if let Some(blurred) = faded_sky {
                        // Use only the original banner's already cached sky colors.
                        let sky = rect(0.48, 0.015, 0.47, 0.54);
                        p.image(a, r, blurred, sky, Color::white(0.22));
                        p.gradient(a, r, INK.fade(0.22), INK.fade(0.74), vec2(0., 1.));
                    }
                }
            }
            p.stroke(a, r, 1., Color::white(if accessible { 0.16 } else { 0.08 }));
            return;
        }

        let song = self.audio.now_playing.as_ref();
        let hue = song
            .and_then(|song| self.art.color(&song.art).or(song.color))
            .map(Color::hex)
            .unwrap_or(Color::hex(0x245047));
        let blurred = if !accessible {
            song.and_then(|song| self.art.blurred_in(ui.ctx, &song.art))
        } else {
            None
        };
        let mut p = ui.painter();

        // A stationary, dark wash belongs to the current album, not the global
        // background. Only the cached tiny blur is used; the playing art/Canvas
        // above stays sharp. Missing covers keep the same quiet palette.
        let top = base.lerp(hue, if accessible { 0.10 } else { 0.22 });
        let bottom = base.lerp(INK, 0.52);
        p.gradient(a, r, top, bottom, vec2(0.14, 1.));

        if !accessible {
            if let Some(img) = blurred {
                let uv = ui_kit::fill_uv(1., a);
                p.image(a, r, img, uv, Color::white(0.91));
                // The header is visible above the art and the dim metadata below.
                // Keep even white artwork sufficiently dark for secondary text.
                p.gradient(
                    a,
                    r,
                    Color::hex(0x071018).fade(0.64),
                    Color::hex(0x071018).fade(0.86),
                    vec2(0.08, 1.),
                );
            }
        }
        p.stroke(a, r, 1., Color::white(if accessible { 0.16 } else { 0.08 }));
    }

    pub fn aurora_details(&mut self, ui: &mut Ui) {
        let a = ui.available().shrink2(vec2(14., 12.));
        let header = sub(a, 0., 0., a.width(), 37.);
        text(
            ui,
            sub(header, 2., 0., a.width() - 42., 37.),
            tr("Now playing"),
            16.,
            Weight::Semibold,
            text_color(),
        );
        if icon(
            ui,
            "aurora-close",
            sub(header, a.width() - 35., 1., 34., 34.),
            Icon::Close,
            tr("Close panel"),
            false,
        ) {
            self.v.pane = Pane::None;
        }
        let body = sub(a, 0., 49., a.width(), (a.height() - 49.).max(1.));
        ui.in_rect("aurora-details-body", body, |ui| {
            ScrollArea::new()
                .id("aurora-now")
                .fade(2., 14.)
                .show(ui, |ui| {
                    let Some(song) = self.audio.now_playing.clone() else {
                        state(
                            ui,
                            Icon::Music,
                            tr("Nothing playing"),
                            tr("Details appear when a song plays"),
                            None,
                        );
                        return;
                    };
                    let w = ui.available_width();
                    let h = if self.has_active_canvas() {
                        (w * 1.46).min((body.height() * 0.65).max(w))
                    } else {
                        w
                    };
                    let art = row(ui, h);
                    self.now_art(ui, art);
                    if hit(ui, "aurora-expand", art, tr("Expand player"))
                        .0
                        .clicked()
                    {
                        self.expand_player();
                    }
                    ui.space(15.);
                    let l = clamp(
                        ui,
                        &song.title,
                        23.,
                        Weight::Semibold,
                        (w - 40.).max(20.),
                        2,
                    );
                    let head = row(ui, l.size.y.max(34.));
                    ui.painter().text(head.min, &l, text_color());
                    self.heart(
                        ui,
                        "aurora-like",
                        sub(head, w - 34., 0., 34., 34.),
                        &song,
                        1.,
                    );
                    let by = row(ui, 23.);
                    self.artist_line(ui, ui.make_id("by"), by, &song, 14.);
                    let entries: Vec<_> = self
                        .audio
                        .upcoming
                        .iter()
                        .take(3)
                        .map(|e| e.track.clone())
                        .collect();
                    if !entries.is_empty() {
                        ui.space(18.);
                        let line = row(ui, 1.);
                        ui.painter().fill(line, 0., Color::white(0.075));
                        ui.space(17.);
                        let header = row(ui, 24.);
                        text(
                            ui,
                            sub(header, 0., 0., w - 50., 24.),
                            tr("Next"),
                            15.,
                            Weight::Semibold,
                            text_color(),
                        );
                        if icon(
                            ui,
                            "aurora-queue",
                            sub(header, w - 35., -4., 32., 32.),
                            Icon::MusicQueue,
                            tr("Queue"),
                            false,
                        ) {
                            self.flip(Pane::Queue);
                        }
                        ui.space(8.);
                        for (i, t) in entries.iter().enumerate() {
                            let b = row(ui, 49.);
                            let (r, hv) = hit(ui, ("up", i), b, &t.title);
                            ui.painter().fill(b, 6., Color::white(0.05 * hv));
                            self.cover(ui, sub(b, 1., 4., 40., 40.), &t.art, false, Icon::Music);
                            text(
                                ui,
                                sub(b, 52., 4., w - 56., 21.),
                                &t.title,
                                13.5,
                                Weight::Semibold,
                                text_color(),
                            );
                            text(
                                ui,
                                sub(b, 52., 25., w - 56., 17.),
                                &t.artist_names,
                                12.,
                                Weight::Regular,
                                muted_color(),
                            );
                            if r.clicked() {
                                self.play_next_up(ui.ctx, i);
                            }
                        }
                    }
                })
        });
    }

    pub fn aurora_player(&mut self, ui: &mut Ui, a: Rect, small: bool) {
        let p = css::active();
        ui.painter()
            .fill(a, self.look.radius, p.surface_bg.unwrap_or(INK));
        ui.painter().stroke(
            a,
            self.look.radius,
            1.,
            p.surface_border.unwrap_or(Color::white(0.08)),
        );
        if a.width() < 1000. {
            return self.player_bar(ui, a, small);
        }
        let w = a.width();
        let span = (w * 0.34).clamp(280., 510.);
        let start = (w - span) * 0.5;
        let speaking = self.bar_track(
            ui,
            sub(a, 17., 14., 54., 54.),
            sub(a, 86., 17., start - 110., 50.),
        );
        self.transport(ui, vec2(a.center().x, a.top() + 29.), 0.86);
        if !speaking {
            self.progress(ui, sub(a, start, 48., span, 30.));
        }
        self.bar_tools(ui, a, start - 20., self.dj_access == Some(true));
        // A still horizon motif, not fabricated sound-level or track-waveform data.
        let left = a.left() + 18.;
        let len = w - 36.;
        let base = a.top() + 2.;
        let mut prev = vec2(left, base);
        for i in 1..=72 {
            let t = i as f32 / 72.;
            let e = (std::f32::consts::PI * t).sin().powi(6);
            let y = base + e * (0.8 + (t * 36.).sin() + 0.45 * (t * 69.).cos());
            let next = vec2(left + len * t, y);
            ui.painter()
                .line(prev, next, 1.25, accent_color().fade(0.10 + 0.35 * e));
            prev = next;
        }
    }
}
