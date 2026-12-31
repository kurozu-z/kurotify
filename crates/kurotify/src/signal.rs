//! Signal. The transport, library and page actions use the same models as the other skins.
use super::*;

pub const AMBER: Color = Color::hex(0xffb34b);
const BLACK: Color = Color::hex(0x111214);
pub const SETTINGS: &[appearance::Setting] = &[appearance::Setting::switch(
    "featured",
    "Featured records",
    true,
)];

pub fn palette() -> css::CustomTheme {
    css::CustomTheme {
        bg_top: Some(Color::hex(0x18191b)),
        bg_bottom: Some(Color::hex(0x151618)),
        text: Some(Color::hex(0xf4f4f2)),
        muted: Some(Color::hex(0xb4b7bb)),
        faint: Some(Color::hex(0x92969c)),
        ink: Some(BLACK),
        accent: Some(AMBER),
        button_bg: Some(Color::hex(0x303135)),
        button_hover_bg: Some(Color::hex(0x44484e)),
        button_border: Some(Color::white(0.09)),
        button_active_color: Some(BLACK),
        play_color: Some(BLACK),
        panel: Some(Color::hex(0x24262a)),
        surface_bg: Some(Color::hex(0x212225)),
        surface_border: Some(Color::white(0.075)),
        button_radius: Some(8.),
        cover_radius: Some(6.),
        ..Default::default()
    }
}

fn panel(ui: &mut Ui, a: Rect, r: f32) {
    let c = css::active();
    let mut p = ui.painter();
    p.fill(a, r, c.surface_bg.unwrap_or(Color::hex(0x212225)));
    p.stroke(a, r, 1., c.surface_border.unwrap_or(Color::white(0.08)));
}

impl Desk {
    pub fn theme_background(&mut self, ctx: &mut Context) {
        let s = ctx.screen;
        let theme = css::active();
        ctx.background().gradient(
            s,
            0.,
            theme.bg_top.unwrap_or(BLACK),
            theme.bg_bottom.unwrap_or(BLACK),
            vec2(0., 1.),
        );
        self.draw_custom_wall(ctx);
    }

    pub fn signal_library(&mut self, ctx: &mut Context, a: Rect, folded: bool, alpha: f32) {
        region(ctx, "signal-shelf", a, |ui| {
            ui.opacity = alpha;
            ui.clip = ui.clip.intersect(a);
            panel(ui, a, self.look.radius);
            if folded {
                return self.rail(ui);
            }
            let logo = sub(a, 16., 4., a.width() - 32., 48.);
            for (i, h) in [8., 17., 26., 13., 19.].into_iter().enumerate() {
                ui.painter().fill(
                    sub(logo, i as f32 * 5., 24. - h * 0.5, 3., h),
                    1.,
                    accent_color(),
                );
            }
            text(
                ui,
                sub(logo, 32., 0., logo.width() - 32., 48.),
                "Signal",
                20.,
                Weight::Semibold,
                WHITE,
            );
            if hit(ui, "signal-logo", logo, tr("Home")).0.clicked() {
                self.visit(Route::home())
            }
            ui.painter().fill(
                sub(a, 16., 56., a.width() - 32., 1.),
                0.,
                Color::white(0.09),
            );
            ui.in_rect(
                "shelf",
                sub(a, 0., 60., a.width(), a.height() - 60.),
                |ui| self.shelf(ui),
            );
        });
    }

    pub fn signal_nav(&mut self, ctx: &mut Context, a: Rect, shown: f32) {
        if a.width() < 548. {
            return self.toolbar(ctx, a, shown, 1.);
        }
        region(ctx, "signal-nav", a, |ui| {
            ui.opacity = shown;
            let slot = |x, w| sub(a, x, 0., w, a.height());
            self.history_buttons(ui, slot(0., 68.));
            if icon(
                ui,
                "home",
                slot(72., 40.),
                Icon::Home,
                tr("Home"),
                matches!(self.route, Route::Home(_)),
            ) {
                self.visit(Route::home());
            }
            let mut end = a.width() - 40.;
            self.me(ui, slot(end, 40.));
            end -= 12.;
            if self.dj_access == Some(true) && ui.ctx.screen.width() - 2. * self.look.gap >= 1000. {
                end -= 40.;
                self.dj_button(ui, slot(end, 36.));
            }
            end -= 41.;
            if icon(
                ui,
                "audio",
                slot(end, 38.),
                Icon::Sliders,
                tr("Audio Enhancer"),
                false,
            ) {
                self.open_kuro_modal(ui.ctx, crate::kurotify_modals::KuroModal::AudioEnhancer);
            }
            let width = (end - 144.).min(480.);
            ui.in_rect(
                "search",
                sub(a, 128., (a.height() - 40.) * 0.5, width, 40.),
                |ui| self.search_box(ui, width, tr("Search")),
            );
        });
    }

    pub fn signal_player(&mut self, ui: &mut Ui, a: Rect, small: bool) {
        panel(ui, a, self.look.radius);
        let w = a.width();
        if w < 1000. {
            return self.player_bar(ui, a, small);
        }
        let span = (w * 0.34).clamp(320., 560.);
        let start = (w - span) * 0.5;
        let speaking = self.bar_track(
            ui,
            sub(a, 16., 16., 56., 56.),
            sub(a, 84., 20., start - 100., 48.),
        );
        self.transport(ui, vec2(a.center().x, a.top() + 28.), 0.92);
        if !speaking {
            self.progress(ui, sub(a, start, 48., span, 32.));
        }
        self.bar_tools(ui, a.translate(vec2(0., 2.)), start - 24., false);
    }

    pub fn signal_home(
        &mut self,
        ui: &mut Ui,
        data: &HomeData,
        labels: &[&str],
        active: usize,
        main: bool,
    ) -> Option<usize> {
        let w = ui.available_width();
        if main && self.extra.theme_switch("featured") && w >= 570. {
            let mut featured = Vec::new();
            for c in data
                .sections
                .iter()
                .flat_map(|s| s.cards.iter())
                .filter(|c| {
                    matches!(c.kind, EntityKind::Playlist | EntityKind::Album)
                        && !c.art.sources.is_empty()
                })
            {
                if !featured.iter().any(|x: &&Card| x.uri == c.uri) {
                    featured.push(c);
                }
                if featured.len() >= 10 {
                    break;
                }
            }
            if !featured.is_empty() {
                let idx = self.v.signal_record % featured.len();
                let c = featured[idx];
                let compact = ui.ctx.screen.height() < 640.;
                let h = if compact {
                    178.
                } else {
                    (w * 0.26).clamp(236., 312.)
                };
                let a = row(ui, h);
                let radius = self.look.radius;
                let base = css::active().bg_bottom.unwrap_or(BLACK);
                ui.painter().fill(a, radius, base);
                let width = (w * 0.70).min(h * 2.65);
                let photo = sub(a, w - width, 0., width, h);
                if let Some((id, alpha, aspect)) = self.photo_ready(ui.ctx, &c.art, width) {
                    ui.painter().image(
                        photo,
                        radius,
                        id,
                        ui_kit::fill_uv(aspect, photo),
                        Color::WHITE.fade(alpha),
                    );
                    ui.painter().gradient(
                        sub(photo, 0., 0., width * 0.84, h),
                        0.,
                        base,
                        base.fade(0.),
                        vec2(1., 0.),
                    );
                    ui.painter().gradient(
                        a,
                        radius,
                        Color::black(0.),
                        Color::black(0.26),
                        vec2(0., 1.),
                    );
                }
                ui.painter().stroke(a, radius, 1., Color::white(0.10));
                let x = if compact {
                    16.
                } else {
                    (w * 0.009).round().clamp(6., 11.) * 4.
                };
                let span = w * 0.76;
                let kind = if c.kind == EntityKind::Album {
                    tr("Album")
                } else {
                    tr("Playlist")
                };
                tag(ui, sub(a, x, x - 4., span, 20.), kind);
                let title = sub(a, x, x + 25., span, h - 2. * x - 87.);
                let size = if compact {
                    34.
                } else {
                    (w * 0.056).clamp(34., 62.)
                };
                let used = headline(ui, title, &c.title, size);
                if !c.subtitle.is_empty()
                    && tr(&c.subtitle) != kind
                    && used + 24. < title.height() + 12.
                {
                    text(
                        ui,
                        sub(a, x, x + used + 30., span, 24.),
                        &c.subtitle,
                        17.,
                        Weight::Medium,
                        Color::white(0.88),
                    );
                }
                let (r, _) = hit(ui, "feature", sub(a, 0., 0., w, h - x - 55.), &c.title);
                if r.clicked() {
                    self.choose(ui.ctx, c, false);
                }
                if r.secondary_clicked {
                    self.popup(ui.ctx, self.card_target(c))
                }
                let playing = self.audio.is_context_active(&c.uri) && self.audio.is_on();
                let label = if playing { tr("Pause") } else { tr("Play") };
                let bw = (ui.ctx.measure(label, 15., Weight::Semibold).x / 4.).ceil() * 4. + 64.;
                let y = h - x - 44.;
                let play = sub(a, x, y, bw, 44.);
                let (r, hv) = hit(ui, "listen", play, label);
                let skin = css::active();
                let fg = skin.play_color.unwrap_or(BLACK);
                ui.painter().fill(
                    play,
                    skin.button_radius.unwrap_or(6.),
                    skin.play_bg
                        .unwrap_or(accent_color())
                        .lerp(Color::WHITE, 0.15 * hv),
                );
                ui.painter().icon(
                    play.min + vec2(24., 22.),
                    15.,
                    if playing { Icon::Pause } else { Icon::Play },
                    fg,
                );
                center(
                    ui,
                    sub(play, 36., 0., bw - 52., 44.),
                    label,
                    15.,
                    Weight::Semibold,
                    fg,
                );
                if r.clicked() {
                    self.choose(ui.ctx, c, true);
                }
                if featured.len() > 1 {
                    let nav = sub(a, w - x - 144., y, 144., 44.);
                    ui.painter().fill(nav, 8., Color::black(0.54));
                    ui.painter().stroke(nav, 8., 1., Color::white(0.18));
                    center(
                        ui,
                        nav,
                        &format!("{}  /  {}", idx + 1, featured.len()),
                        13.,
                        Weight::Semibold,
                        Color::WHITE,
                    );
                    for (prev, ic, dx) in [
                        (true, Icon::ChevronLeft, 0.),
                        (false, Icon::ChevronRight, 100.),
                    ] {
                        if icon(
                            ui,
                            ("record", prev),
                            sub(nav, dx, 0., 44., 44.),
                            ic,
                            if prev { tr("Previous") } else { tr("Next") },
                            false,
                        ) {
                            self.v.signal_record =
                                (idx + if prev { featured.len() - 1 } else { 1 }) % featured.len();
                        }
                    }
                }
                ui.space(20.);
            }
        }
        let picked = self.choices(ui, "facets", labels, active);
        ui.space(4.);
        for section in data.sections.iter().filter(|s| !s.cards.is_empty()) {
            let label = if section.title.is_empty() {
                tr("Recently played")
            } else {
                tr(&section.title)
            };
            self.home_strip(
                ui,
                label,
                &section.cards,
                Route::whole(section).map(|r| (r, section.total)),
            );
        }
        picked
    }

    pub fn record_header(
        &mut self,
        ui: &mut Ui,
        album: &AlbumPage,
        head: &pages::Head,
        order: Option<&[usize]>,
    ) {
        let w = ui.available_width();
        let z = (w * 0.235).clamp(198., 256.);
        let pad = if css::tidal() { 0. } else { 24. };
        let a = row(ui, z + 2. * pad);
        if pad > 0. {
            panel(ui, a, self.look.radius);
        }
        let art = sub(a, pad, pad, z, z);
        self.hero_cover(ui, art, &album.art, false, Icon::Music);
        let x = z + pad + 28.;
        let span = w - x - pad;
        let label = [
            tr("Album").to_owned(),
            album.year.clone(),
            format_duration_long(album.total_ms),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("    /    ");
        let meta = sub(a, x, pad + 4., span, 20.);
        if css::tidal() {
            text(ui, meta, &label, 14., Weight::Medium, muted_color());
        } else {
            tag(ui, meta, &label);
        }
        let title = sub(a, x, pad + 32., span, z - 116.);
        let used = headline(ui, title, &album.title, (span * 0.082).clamp(34., 64.));
        let artist = sub(a, x, pad + 36. + used, span, 28.);
        let (r, hv) = hit(ui, "by", artist, &album.artist_names);
        text(
            ui,
            artist,
            &album.artist_names,
            18.,
            Weight::Medium,
            muted_color().lerp(WHITE, hv),
        );
        if r.clicked() {
            if let Some(by) = album.artists.first() {
                self.go(Route::item(&by.uri));
            }
        }
        let buttons = sub(a, x, pad + z - 52., span, 52.);
        let end = self.actions(ui, buttons, head, order);
        self.v.head_actions = Rect {
            min: buttons.min + vec2(end + 8., 0.),
            max: buttons.max,
        };
        ui.space(if css::tidal() { 24. } else { 16. });
    }
}

fn tag(ui: &mut Ui, a: Rect, s: &str) {
    ui.painter()
        .fill(sub(a, 0., 9., 24., 3.), 1., accent_color());
    text(
        ui,
        sub(a, 32., 0., a.width() - 32., 20.),
        s,
        14.,
        Weight::Semibold,
        accent_color(),
    );
}

fn headline(ui: &mut Ui, a: Rect, s: &str, mut size: f32) -> f32 {
    loop {
        let label = clamp(ui, s, size, Weight::Semibold, a.width(), 2);
        if label.size.y <= a.height() || size <= 22. {
            ui.painter().text(a.min, &label, text_color());
            return label.size.y;
        }
        size -= 2.;
    }
}
