//! Mono's record sleeve layout. The library, queue and transport keep the normal app actions.
use super::*;

pub const SETTINGS: &[appearance::Setting] = &[appearance::Setting::choice(
    "paper",
    "Mono background",
    &["Warm paper", "Graphite"],
)];

fn rule(ui: &mut Ui, a: Rect) {
    ui.painter().fill(
        sub(a, 0., a.height() - 1., a.width(), 1.),
        0.,
        Color::white(0.21),
    )
}

fn headline(ui: &mut Ui, a: Rect, title: &str, size: f32, lines: usize) -> f32 {
    let mut size = size;
    loop {
        let style = TextStyle::new(size).weight(Weight::Bold).wrap(a.width());
        let layout = ui.layout_text(title, &style);
        if layout.size.y <= a.height() && layout.size.y <= size * 1.35 * lines as f32 {
            ui.painter().text(a.min, &layout, WHITE);
            return layout.size.y;
        }
        if size <= 24. {
            let layout = clamp(ui, title, 22., Weight::Bold, a.width(), lines);
            ui.painter().text(a.min, &layout, WHITE);
            return layout.size.y;
        }
        size -= 2.;
    }
}

fn vinyl(ui: &mut Ui, sleeve: Rect) {
    let z = sleeve.width();
    let center = sleeve.center() + vec2(z * 0.36, 0.);
    on_color(ui, |ui| {
        let mut p = ui.painter();
        let disc = |ratio: f32| Rect::from_center_size(center, Vec2::splat(z * ratio));
        p.fill(disc(0.98), Corner::Capsule, Color::hex(0x181818));
        for n in 0..39 {
            let radius = 0.955 - n as f32 * 0.014;
            p.stroke(
                disc(radius),
                Corner::Capsule,
                if n % 9 == 0 { 1.6 } else { 0.75 },
                Color::white(if n % 9 == 0 { 0.18 } else { 0.09 }),
            );
        }
        p.fill(disc(0.34), Corner::Capsule, Color::hex(0xf66739));
    });
}

impl Desk {
    pub fn mono_background(&mut self, ctx: &mut Context) {
        let s = ctx.screen;
        let light =
            self.extra.theme_choice("paper") == "Warm paper" && self.extra.color_theme().is_none();
        css::set_light(light);
        ctx.set_negative(false);
        ctx.background().fill(
            s,
            0.,
            if light {
                Color::hex(0xf5f2ea)
            } else {
                css::active().bg_top.unwrap_or(Color::hex(0x191a1b))
            },
        );
        if self.draw_custom_wall(ctx) && light {
            ctx.background()
                .fill(s, 0., Color::hex(0xf5f2ea).fade(0.72));
        }
        ctx.set_negative(light);
    }
    pub fn mono_nav(&mut self, ctx: &mut Context, a: Rect, alpha: f32) {
        region(ctx, "mono-nav", a, |ui| {
            ui.opacity = alpha;
            let w = a.width();
            let slot = |x: f32, width: f32| sub(a, x, 0., width, a.height());
            let wide = w >= 820.;
            let mut x = 0.;
            if wide {
                let logo = slot(x, 160.);
                text(ui, logo, "Kurotify Mono", 20., Weight::Bold, WHITE);
                if hit(ui, "mono-logo", logo, tr("Home")).0.clicked() {
                    self.go(Route::home())
                }
                x += 168.;
            }
            if w > 535. {
                self.history_buttons(ui, slot(x, 66.));
                x += 76.;
            }
            let compact = w < 685.;
            for (i, label, ic, active) in [
                (0, "Home", Icon::Home, matches!(self.route, Route::Home(_))),
                (1, "Library", Icon::Books, self.v.mono_shelf),
                (2, "Queue", Icon::Queue, self.v.pane == Pane::Queue),
            ] {
                let name = tr(label);
                let width = if compact {
                    35.
                } else {
                    ui.ctx.measure(name, 15., Weight::Medium).x + 26.
                };
                let b = slot(x, width);
                let (r, h) = hit(ui, ("mono-nav", i), b, name);
                let color = Color::white(if active { 1. } else { 0.6 + 0.4 * h });
                if compact {
                    ui.painter().icon(b.center(), 18., ic, color)
                } else {
                    center(ui, b, name, 15., Weight::Medium, color)
                }
                if active {
                    ui.painter()
                        .fill(sub(b, 7., b.height() - 3., width - 14., 3.), 0., WHITE);
                }
                if r.clicked() {
                    match i {
                        0 => self.go(Route::home()),
                        1 => self.v.mono_shelf ^= true,
                        _ => self.flip(Pane::Queue),
                    }
                }
                x += width;
            }
            let mut end = w;
            if w > 470. {
                end -= 38.;
                self.me(ui, slot(end, 38.));
            }
            for (ic, key, route) in [
                (Icon::Gear, "Settings", Route::Settings),
                (Icon::Palette, "Themes", Route::Themes),
            ] {
                end -= 36.;
                if icon(ui, key, slot(end, 36.), ic, tr(key), self.route == route) {
                    self.go(route);
                }
            }
            let width = (end - x - 18.).clamp(70., 300.);
            ui.in_rect(
                "mono-search",
                sub(a, end - width - 8., 2., width, 40.),
                |ui| self.search_box(ui, width, tr("Search")),
            );
            rule(ui, a);
        });
    }

    pub fn mono_player(&mut self, ui: &mut Ui, a: Rect, small: bool) {
        let bg = if ui.ctx.negative() {
            Color::hex(0x141517)
        } else {
            Color::hex(0x111213)
        };
        ui.painter().fill(a, 0., bg);
        ui.painter()
            .fill(sub(a, 0., 0., a.width(), 1.), 0., Color::white(0.18));
        self.player_bar(ui, a, small);
    }

    pub fn mono_home(
        &mut self,
        ui: &mut Ui,
        data: &HomeData,
        labels: &[&str],
        active: usize,
    ) -> Option<usize> {
        let width = ui.available_width();
        let albums: Vec<_> = data
            .sections
            .iter()
            .flat_map(|s| s.cards.iter())
            .filter(|c| c.kind == EntityKind::Album && !c.art.sources.is_empty())
            .collect();
        if width >= 620. && !albums.is_empty() {
            let index = self.v.mono_record % albums.len();
            let c = albums[index];
            let z = (width * 0.29).clamp(220., 386.);
            let h = z + 48.;
            let hero = row(ui, h);
            let sleeve = sub(hero, width - z * 1.39, 19., z, z);
            let space = sleeve.left() - hero.left() - 25.;
            vinyl(ui, sleeve);
            self.cover_plain(ui, sleeve, &c.art, Icon::Music);
            let (r, _) = hit(ui, "mono-sleeve", sleeve, &c.title);
            if r.clicked() {
                self.choose(ui.ctx, c, false)
            }
            if r.secondary_clicked {
                self.popup(ui.ctx, self.card_target(c))
            }
            let tag = sub(hero, 0., 21., space, 20.);
            text(
                ui,
                tag,
                &tr("Album").to_uppercase(),
                12.,
                Weight::Semibold,
                muted_color(),
            );
            let title = sub(hero, 0., 51., space, h - 172.);
            let drawn = headline(ui, title, &c.title, (width * 0.067).min(96.), 2);
            if hit(ui, "mono-name", title, &c.title).0.clicked() {
                self.choose(ui.ctx, c, false)
            }
            text(
                ui,
                sub(hero, 0., title.top() - hero.top() + drawn + 4., space, 32.),
                &c.subtitle,
                21.,
                Weight::Medium,
                muted_color(),
            );
            let y = h - 80.;

            let playing = self.audio.is_context_active(&c.uri) && self.audio.is_on();
            let label = if playing { tr("Pause") } else { tr("Play") };
            let button_width =
                (ui.ctx.measure(label, 15., Weight::Bold).x + 62.).clamp(130., space - 86.);
            let b = sub(hero, 0., y, button_width, 45.);
            let (r, hv) = hit(ui, "mono-listen", b, label);
            ui.painter()
                .fill(b, Corner::Capsule, Color::white(1. - hv * 0.18));
            ui.painter().icon(
                b.min + vec2(25., 22.),
                16.,
                if playing { Icon::Pause } else { Icon::Play },
                Color::BLACK,
            );
            center(
                ui,
                sub(b, 36., 0., button_width - 55., 45.),
                label,
                15.,
                Weight::Bold,
                Color::BLACK,
            );
            if r.clicked() {
                self.choose(ui.ctx, c, true)
            }
            if albums.len() > 1 {
                for (prev, ic, dx) in [
                    (true, Icon::ChevronLeft, 82.),
                    (false, Icon::ChevronRight, 39.),
                ] {
                    if icon(
                        ui,
                        ("records", prev),
                        sub(hero, space - dx, y, 39., 44.),
                        ic,
                        if prev { tr("Previous") } else { tr("Next") },
                        false,
                    ) {
                        self.v.mono_record =
                            (index + if prev { albums.len() - 1 } else { 1 }) % albums.len();
                    }
                }
            }
            rule(ui, hero);
            ui.space(14.);
        }
        let mut picked = None;
        let facets = labels
            .iter()
            .map(|s| ui.ctx.measure(s, 13.5, Weight::Semibold).x + 36.)
            .sum::<f32>();
        for (n, section) in data
            .sections
            .iter()
            .filter(|s| !s.cards.is_empty())
            .enumerate()
        {
            if n > 0 {
                self.home_strip(
                    ui,
                    &section.title,
                    &section.cards,
                    Route::whole(section).map(|r| (r, section.total)),
                );
                continue;
            }
            let label = if section.title.is_empty() {
                tr("Recently played")
            } else {
                tr(&section.title)
            };
            let inline = ui.ctx.measure(label, 24., Weight::Bold).x + 32. + facets <= width;
            if !inline {
                picked = self.choices(ui, "facets", labels, active);
                ui.space(8.);
            }
            let title = row(ui, 42.);
            if inline {
                picked = ui.in_rect(
                    "mono-facets",
                    sub(title, width - facets, 5., facets, 32.),
                    |ui| self.choices(ui, "facets", labels, active),
                );
            }
            text(ui, title, label, 24., Weight::Bold, WHITE);
            ui.space(8.);
            let cols = ((width + 20.) / 185.).floor().clamp(2., 8.) as usize;
            let z = (width + 20.) / cols as f32 - 20.;
            let strip = row(ui, z + 60.);
            if strip.intersects(&ui.clip) {
                for (i, c) in section.cards.iter().take(cols).enumerate() {
                    let tile = sub(strip, (z + 20.) * i as f32, 0., z, z + 56.);
                    let art = sub(tile, 0., 0., z, z);
                    self.card(
                        ui,
                        ("mono-record", &section.title, i),
                        tile,
                        c,
                        self.card_target(c),
                        (art, false),
                        |desk, ui, _, hover| {
                            desk.cover(
                                ui,
                                art,
                                &c.art,
                                false,
                                if c.uri == LIKED {
                                    Icon::Heart
                                } else {
                                    Icon::Music
                                },
                            );
                            text(
                                ui,
                                sub(tile, 0., z + 9., z, 21.),
                                item_title(&c.uri, &c.title),
                                15.,
                                Weight::Semibold,
                                WHITE,
                            );
                            text(
                                ui,
                                sub(tile, 0., z + 31., z, 18.),
                                &c.subtitle,
                                13.,
                                Weight::Regular,
                                muted_color(),
                            );
                            desk.card_play(
                                ui,
                                ui.make_id(("mono-card", &c.uri, i)),
                                sub(art, z - 51., z - 51., 43., 43.),
                                c,
                                hover,
                            )
                        },
                    );
                }
            }
            if section.total.max(section.cards.len()) > cols
                && action(ui, tr("Show all"), Icon::ChevronRight, false)
            {
                self.open_cards_page(
                    ui.ctx,
                    label,
                    None,
                    &section.cards,
                    Route::whole(section),
                    None,
                );
            }
            ui.space(18.);
        }
        picked
    }

    pub fn mono_album(
        &mut self,
        ui: &mut Ui,
        album: &AlbumPage,
        head: &pages::Head,
        order: Option<&[usize]>,
    ) {
        let a = ui.available();
        let z = (a.width() * 0.405)
            .min(505.)
            .min(ui.ctx.screen.height() * 0.56);
        let offset = z + (a.width() * 0.047).min(78.);
        let right = sub(a, offset, 0., a.width() - offset, a.height());
        let height = ui.in_rect("mono-tracks", right, |ui| {
            ui.spacing = 0.;
            let info = row(ui, 34.);
            let label = [
                tr("Album").to_uppercase(),
                album.year.clone(),
                format_duration_long(album.total_ms),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("    /    ");
            text(ui, info, &label, 13., Weight::Medium, muted_color());
            let size = (right.width() * 0.096).clamp(36., 68.);
            let title = ui.available();
            let height = headline(
                ui,
                sub(title, 0., 0., right.width(), size * 2.55),
                &album.title,
                size,
                2,
            );
            ui.space(height + 5.);
            let artist = row(ui, 32.);
            text(ui, artist, &album.artist_names, 21., Weight::Medium, WHITE);
            if let Some(by) = album.artists.first() {
                if hit(ui, "mono-artist", artist, &album.artist_names)
                    .0
                    .clicked()
                {
                    self.go(Route::item(&by.uri));
                }
            }
            ui.space(16.);
            let buttons = row(ui, 52.);
            let end = self.actions(ui, buttons, head, order);
            self.v.head_actions = Rect {
                min: buttons.min + vec2(end + 8., 0.),
                max: buttons.max,
            };
            if album.tracks.len() > 1 {
                self.mix_album(ui, &album.uri);
            }
            let line = row(ui, 14.);
            rule(ui, line);
            ui.space(12.);
            let found = self.found_in_page(ui.ctx, &album.tracks, order);
            let shown = found.as_deref().or(order);
            let custom =
                self.kuro_collection_tools(ui, &album.title, &album.uri, &album.tracks, shown);
            self.rows(
                ui,
                library::Rows {
                    name: &album.title,
                    uri: &album.uri,
                    tracks: &album.tracks,
                    art: false,
                    order: custom.as_deref().or(shown),
                    limit: usize::MAX,
                    own: None,
                    added_by: None,
                },
            );
            ui.space(14.);
            if !album.copyright.is_empty() {
                ui.styled_text(
                    &album.copyright,
                    TextStyle::new(12.).wrap(right.width()),
                    muted_color(),
                );
            }
            ui.used().height()
        });
        let pinned = (ui.clip.top() + 20. - a.top()).clamp(0., (height - z - 40.).max(0.));
        let sleeve = sub(a, 0., pinned + 10., z, z);
        self.hero_cover(ui, sleeve, &album.art, false, Icon::Music);
        let label = sub(a, 0., pinned + z + 21., z, 25.);
        text(ui, label, &album.label, 13., Weight::Medium, muted_color());
        ui.space(height.max(z + 55.));
    }
}
