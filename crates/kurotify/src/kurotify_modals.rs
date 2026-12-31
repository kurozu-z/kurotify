//! Dedicated Liquid Glass plugin modals (Audio Enhancer, Spicy Lyrics, SLT, Syncify)
//! and Profile & Plugins dropdown menu, matching the native Spotify extension workflows.

use super::*;
use rust_glass::context::Order;
use kurotify_player::{EqEffect, BASIC, EQ_MAX_DB};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KuroModal {
    AudioEnhancer,
    SpicyLyrics,
    Slt,
    Syncify,
}

#[derive(Clone, Debug)]
pub struct KuroModalState {
    pub kind: KuroModal,
    pub opened: f64,
    pub closing: Option<f64>,
}

/// Accent green used by Audio Enhancer active controls & badges (clean over dark frosted glass).
const ENHANCER_GREEN: Color = Color {
    r: 0.118,
    g: 0.843,
    b: 0.376,
    a: 1.0,
};

const BAND_LABELS: [&str; 12] = [
    "30 Hz", "60 Hz", "95 Hz", "150 Hz", "250 Hz", "400 Hz", "630 Hz", "1 kHz", "2.4 kHz",
    "4.8 kHz", "8 kHz", "15 kHz",
];

/// Quick presets matching the Audio Enhancer panel (maps directly onto `EQ_PRESETS` indices).
const ENHANCER_PRESETS: &[(&str, usize)] = &[
    ("Flat", 0),
    ("Bass Boost", 2),
    ("Treble", 19),
    ("Vocal", 21),
    ("Electronic", 7),
    ("Rock", 16),
    ("Jazz", 9),
    ("Classical", 4),
    ("Deep", 6),
    ("Loudness", 11),
    ("Hip-Hop", 8),
    ("Pop", 14),
    ("Acoustic", 1),
    ("R&B", 15),
    ("Dance", 5),
    ("Piano", 13),
    ("Lounge", 12),
    ("Spoken", 18),
];

/// Cinema artwork uses cover fill without distortion; caption and lyrics stay in their columns.
fn cinema_art(column: Rect, caption_w: f32, caption_h: f32, aspect: f32) -> Rect {
    let margin = if aspect < 1. { 8. } else { 16. };
    let h = (caption_w / aspect).min((column.height() - caption_h - margin).max(0.));
    let w = h * aspect;
    rect(column.center().x - w * 0.5, column.center().y - (h + caption_h) * 0.5, w, h)
}

impl Desk {
    pub fn open_kuro_modal(&mut self, ctx: &mut Context, kind: KuroModal) {
        self.v.kuro_modal = Some(KuroModalState {
            kind,
            opened: ctx.time,
            closing: None,
        });
        ctx.request_repaint();
    }

    pub fn close_kuro_modal(&mut self, now: f64) {
        if let Some(m) = self.v.kuro_modal.as_mut() {
            if m.closing.is_none() {
                m.closing = Some(now);
            }
        }
    }

    pub fn profile_menu_id() -> Id {
        Id::new("kuro-profile-menu")
    }

    /// Profile & Plugins popup menu opened from the top-right avatar (like Spotify's profile menu).
    pub fn kuro_profile_menu(&mut self, ctx: &mut Context) {
        let id = Self::profile_menu_id();
        let ru = i18n::current() == Language::Russian;
        let mut open_modal: Option<KuroModal> = None;
        let mut go_route: Option<Route> = None;
        let mut logout = false;
        let mut close = false;

        rust_glass::widgets::popup::popup(ctx, id, self.v.kuro_me_rect, 256., |ui| {
            if ui.add(MenuItem::new(tr("Profile")).icon(Icon::User)).clicked() {
                go_route = Some(self.own_profile_route().unwrap_or(Route::Profile));
                close = true;
            }
            if ui
                .add(MenuItem::new(tr("Settings")).icon(Icon::Gear))
                .clicked()
            {
                go_route = Some(Route::Settings);
                close = true;
            }
            if ui
                .add(MenuItem::new(tr("Themes")).icon(Icon::Palette))
                .clicked()
            {
                go_route = Some(Route::Themes);
                close = true;
            }
            ui.separator();
            if ui
                .add(
                    MenuItem::new(if ru {
                        "Audio Enhancer (Auto-EQ ±12 дБ)"
                    } else {
                        "Audio Enhancer (Auto-EQ ±12 dB)"
                    })
                    .icon(Icon::Sliders)
                    .checked(self.extra.eq_enabled && self.extra.kuro_auto_genre),
                )
                .clicked()
            {
                open_modal = Some(KuroModal::AudioEnhancer);
                close = true;
            }
            if ui
                .add(
                    MenuItem::new(if ru {
                        "Spicy Lyrics — Настройки"
                    } else {
                        "Spicy Lyrics Settings"
                    })
                    .icon(Icon::Lyrics),
                )
                .clicked()
            {
                open_modal = Some(KuroModal::SpicyLyrics);
                close = true;
            }
            if ui
                .add(
                    MenuItem::new(if ru {
                        "[SLT] Переводчик текстов"
                    } else {
                        "[SLT] Spicy Lyric Translator"
                    })
                    .icon(Icon::Sparkles)
                    .checked(self.extra.kuro_slt_enabled),
                )
                .clicked()
            {
                open_modal = Some(KuroModal::Slt);
                close = true;
            }
            if ui
                .add(
                    MenuItem::new(if ru {
                        "Syncify — Резервные копии"
                    } else {
                        "Syncify Backups"
                    })
                    .icon(Icon::Download),
                )
                .clicked()
            {
                open_modal = Some(KuroModal::Syncify);
                close = true;
            }
            ui.separator();
            if ui
                .add(MenuItem::new(tr("Sign out")).icon(Icon::Close))
                .clicked()
            {
                logout = true;
                close = true;
            }
        });

        if close {
            ctx.set_popup(id, false);
        }
        if let Some(route) = go_route {
            if self.route != route {
                self.v.next_transition = Some(Transition::SlideX(1.0));
            }
            self.go(route);
        }
        if let Some(modal) = open_modal {
            self.open_kuro_modal(ctx, modal);
        }
        if logout {
            self.popup(ctx, menus::Menu::Logout);
        }
    }

    /// Renders whichever floating Kurotify plugin modal is currently open.
    pub fn kuro_modal_overlay(&mut self, ctx: &mut Context) {
        let Some(m) = self.v.kuro_modal.clone() else {
            return;
        };
        let reduce = self.extra.reduce;
        let now = ctx.time;
        let closing = m.closing.is_some();
        let t = if reduce {
            if closing { 0. } else { 1. }
        } else if let Some(closed) = m.closing {
            (1. - stage::phase(now, closed, 0.18)).clamp(0., 1.)
        } else {
            stage::phase(now, m.opened, 0.22)
        };
        if closing && t <= 0.001 {
            self.v.kuro_modal = None;
            return;
        }
        if t < 1. {
            ctx.request_repaint();
        }
        let screen = ctx.screen;
        let (max_w, max_h) = match m.kind {
            KuroModal::AudioEnhancer => (640., 680.),
            KuroModal::SpicyLyrics => (690., 530.),
            KuroModal::Slt => (620., 640.),
            KuroModal::Syncify => (540., 380.),
        };
        let w = (screen.width() - 64.).clamp(380., max_w);
        let h = (screen.height() - 88.).clamp(320., max_h);
        let area = Rect::from_center_size(screen.center(), vec2(w, h));

        let block = ctx.layer(Id::new("kuro-modal-scrim"), Order::Modal);
        ctx.interact(Id::new("kuro-modal-block"), screen, screen, block, Sense::Click);
        {
            let mut p = ctx.painter(block, screen);
            if !reduce && t > 0.01 {
                p.blur(screen, 0., 18. * t);
            }
            p.fill(screen, 0., Color::black(0.52 * t));
        }

        let outside = !closing && ctx.pressed_outside(area);
        let escape = !closing && ctx.input.take_key(Key::Escape);
        let mut close_now = outside || escape;
        let mut switch_to: Option<KuroModal> = None;

        Panel::new("kuro-modal-panel", area)
            .order(Order::Modal)
            .presence(t)
            .corner(22.)
            .padding(22.)
            .show(ctx, |ui| {
                ui.opacity = t;
                let ru = i18n::current() == Language::Russian;
                let title = match m.kind {
                    KuroModal::AudioEnhancer => "Audio Enhancer",
                    KuroModal::SpicyLyrics => "Spicy Lyrics",
                    KuroModal::Slt => "[SLT] Spicy Lyric Translator",
                    KuroModal::Syncify => "Syncify",
                };
                let head = row(ui, 38.);
                text(
                    ui,
                    sub(head, 0., 0., head.width() - 44., 36.),
                    title,
                    21.,
                    Weight::Bold,
                    WHITE,
                );
                if icon(
                    ui,
                    "kuro-modal-close",
                    sub(head, head.width() - 36., 1., 36., 36.),
                    Icon::Close,
                    tr("Close"),
                    false,
                ) {
                    close_now = true;
                }
                ui.space(6.);

                let body_h = (ui.available().height() - 4.).max(120.);
                if m.kind == KuroModal::SpicyLyrics {
                    if self.modal_spicy_lyrics_tabbed(ui, ru, body_h) {
                        switch_to = Some(KuroModal::Slt);
                    }
                } else {
                    let scroll_id = match m.kind {
                        KuroModal::AudioEnhancer => "kuro-modal-ae",
                        KuroModal::SpicyLyrics => "kuro-modal-sl",
                        KuroModal::Slt => "kuro-modal-slt",
                        KuroModal::Syncify => "kuro-modal-sync",
                    };
                    ScrollArea::new()
                        .id(scroll_id)
                        .height(body_h)
                        .show(ui, |ui| {
                            ui.spacing = 10.;
                            match m.kind {
                                KuroModal::AudioEnhancer => self.modal_audio_enhancer(ui, ru),
                                KuroModal::SpicyLyrics => {}
                                KuroModal::Slt => self.modal_slt(ui, ru),
                                KuroModal::Syncify => self.modal_syncify(ui, ru),
                            }
                        });
                }
            });

        if let Some(next) = switch_to {
            self.open_kuro_modal(ctx, next);
        } else if close_now {
            self.close_kuro_modal(now);
        }
    }

    /// Floating Audio Enhancer modal matching the Spotify extension (Auto-EQ card, presets grid,
    /// Preamp, ±12 dB horizontal band sliders, Bass Boost, Effects).
    fn modal_audio_enhancer(&mut self, ui: &mut Ui, ru: bool) {
        let w = ui.available_width();
        let before_profile = self.extra.profile();
        let mut persist = false;

        // Top master status bar: Status ACTIVE/OFF + Power toggle button
        let status_row = row(ui, 38.);
        let on = self.extra.eq_enabled;
        let st_txt = if ru {
            if on { "Статус: АКТИВЕН" } else { "Статус: ВЫКЛЮЧЕН" }
        } else if on {
            "Status: ACTIVE"
        } else {
            "Status: OFF"
        };
        text(
            ui,
            sub(status_row, 0., 0., w - 130., 36.),
            st_txt,
            14.5,
            Weight::Bold,
            if on { ENHANCER_GREEN } else { MUTED },
        );
        let toggle_lbl = if ru {
            if on { "Выключить" } else { "Включить" }
        } else if on {
            "Turn Off"
        } else {
            "Turn On"
        };
        if pill(
            ui,
            "ae-master",
            sub(status_row, w - 118., 1., 118., 34.),
            toggle_lbl,
            None,
            on,
        ) {
            self.extra.eq_enabled ^= true;
            persist = true;
        }

        // Auto-EQ card with green accent border when active (matching Screenshot 7)
        let song = self.audio.now_playing.clone();
        let has_track = song.is_some();
        let track_uri = song.as_ref().map(|s| s.uri.clone()).unwrap_or_default();
        let has_saved_track = !track_uri.is_empty() && self.extra.kuro_track_eq.contains_key(&track_uri);
        let card_h = if has_track { 154. } else { 104. };
        let card = row(ui, card_h);
        let active_auto = self.extra.eq_enabled && self.extra.kuro_auto_genre;
        ui.painter().fill(
            card,
            14.,
            if active_auto {
                ENHANCER_GREEN.fade(0.10)
            } else {
                Color::white(0.05)
            },
        );
        ui.painter().stroke(
            card,
            14.,
            1.2,
            if active_auto {
                ENHANCER_GREEN.fade(0.55)
            } else {
                Color::white(0.12)
            },
        );
        let inner = card.shrink(14.);
        text(
            ui,
            sub(inner, 0., 0., inner.width() - 64., 24.),
            if ru {
                "Auto-EQ (Интеллектуальный авто-жанр)"
            } else {
                "Smart Auto-EQ (AutoGenre)"
            },
            15.,
            Weight::Bold,
            WHITE,
        );
        let mut auto_on = self.extra.kuro_auto_genre;
        if ui
            .in_rect("ae-auto-switch", sub(inner, inner.width() - 52., 0., 52., 28.), |ui| {
                ui.add(Toggle::new(&mut auto_on).scale(0.84).tint(ENHANCER_GREEN))
            })
            .changed()
        {
            self.extra.kuro_auto_genre = auto_on;
            self.v.eq.last_eq = None;
            persist = true;
        }
        text(
            ui,
            sub(inner, 0., 28., inner.width(), 20.),
            if ru {
                "Определяет жанр трека и автоматически применяет профиль эквалайзера."
            } else {
                "Detects the track genre and applies the optimal EQ profile automatically."
            },
            12.5,
            Weight::Regular,
            MUTED,
        );
        // Auto-EQ toast notifications toggle
        let mut notify = self.extra.kuro_auto_eq_notify;
        let notif_lbl = if ru {
            "Показывать уведомление при смене пресета"
        } else {
            "Show notification when preset changes"
        };
        if ui
            .in_rect("ae-notify", sub(inner, 0., 54., 46., 24.), |ui| {
                ui.add(Toggle::new(&mut notify).scale(0.74).tint(ENHANCER_GREEN))
            })
            .changed()
        {
            self.extra.kuro_auto_eq_notify = notify;
            persist = true;
        }
        text(
            ui,
            sub(inner, 52., 54., inner.width() - 52., 24.),
            notif_lbl,
            12.5,
            Weight::Medium,
            WHITE.fade(0.86),
        );

        if let Some(t) = song {
            let preset_name = if has_saved_track {
                if ru { "Сохранённый профиль трека" } else { "Saved track profile" }
            } else if let Some(fam) = self.v.eq.genre {
                fam.label(ru)
            } else if ru {
                "Базовая кривая"
            } else {
                "Base curve"
            };
            let line_txt = format!("{} — {} · {}", t.title, t.artist_names, preset_name);
            text(
                ui,
                sub(inner, 0., 82., inner.width(), 20.),
                &line_txt,
                12.5,
                Weight::Semibold,
                if active_auto || has_saved_track { ENHANCER_GREEN } else { MUTED },
            );
            let save_lbl = if ru {
                "Сохранить для этого трека"
            } else {
                "Save for this track"
            };
            let sw = (ui.ctx.measure(save_lbl, 12.5, Weight::Semibold).x + 28.).min(inner.width() * 0.65);
            if pill(
                ui,
                "ae-save-track",
                sub(inner, 0., 106., sw, 28.),
                save_lbl,
                None,
                has_saved_track,
            ) {
                self.extra.kuro_track_eq.insert(t.uri.clone(), self.extra.profile().curve);
                self.v.eq.last_eq = None;
                persist = true;
                ui.ctx.toast(
                    Some(Icon::Check),
                    if ru {
                        format!("EQ сохранён для «{}»", t.title)
                    } else {
                        format!("EQ saved for \"{}\"", t.title)
                    },
                );
            }
            if has_saved_track {
                let clr = if ru { "Удалить" } else { "Remove" };
                let cw = ui.ctx.measure(clr, 12., Weight::Semibold).x + 24.;
                if pill(
                    ui,
                    "ae-del-track",
                    sub(inner, sw + 8., 106., cw, 28.),
                    clr,
                    None,
                    false,
                ) {
                    self.extra.kuro_track_eq.remove(&t.uri);
                    self.v.eq.last_eq = None;
                    persist = true;
                }
            }
        }

        // Presets grid (matching Screenshot 7)
        let hdr = row(ui, 24.);
        text(
            ui,
            hdr,
            if ru { "Пресеты" } else { "Presets" },
            14.,
            Weight::Bold,
            WHITE,
        );
        let mut cursor_x = 0f32;
        let mut cur_row = row(ui, 30.);
        for &(name, idx) in ENHANCER_PRESETS {
            let pw = ui.ctx.measure(name, 12.5, Weight::Semibold).x + 24.;
            if cursor_x > 0. && cursor_x + pw > w {
                cur_row = row(ui, 30.);
                cursor_x = 0.;
            }
            let active = self.extra.eq_preset == idx && self.extra.eq_name.is_none();
            let rect_btn = sub(cur_row, cursor_x, 0., pw, 28.);
            let (r, h) = ui_kit::hit(ui, ("ae-preset", idx), rect_btn, name);
            let bg = if active {
                ENHANCER_GREEN
            } else {
                Color::white(0.08 + 0.08 * h)
            };
            ui.painter().fill(rect_btn, Corner::Capsule, bg);
            center(
                ui,
                rect_btn,
                name,
                12.5,
                Weight::Semibold,
                if active { Color::hex(0x09140d) } else { WHITE },
            );
            if r.clicked() {
                self.extra.preset(idx);
                self.v.eq.last_eq = None;
                persist = true;
            }
            cursor_x += pw + 6.;
        }

        // Preamp card
        let pre_card = row(ui, 68.);
        ui.painter().fill(pre_card, 12., Color::white(0.045));
        let pi = pre_card.shrink(12.);
        text(ui, sub(pi, 0., 0., 120., 20.), "Preamp", 13.5, Weight::Bold, WHITE);
        let mut auto_pre = self.extra.eq_preamp.is_none();
        let auto_lbl = if ru { "Авто" } else { "Auto" };
        let aw = ui.ctx.measure(auto_lbl, 12., Weight::Medium).x + 56.;
        if ui
            .in_rect("ae-pre-auto", sub(pi, pi.width() - aw, -2., 44., 24.), |ui| {
                ui.add(Toggle::new(&mut auto_pre).scale(0.72).tint(ENHANCER_GREEN))
            })
            .changed()
        {
            self.extra.eq_preamp = if auto_pre {
                None
            } else {
                Some((self.player.equalizer().preamp_db() * 2.).round() * 0.5)
            };
            self.extra.edited();
            persist = true;
        }
        text(
            ui,
            sub(pi, pi.width() - aw + 48., 0., aw - 48., 20.),
            auto_lbl,
            12.,
            Weight::Medium,
            MUTED,
        );
        let mut pre_val = self.extra.eq_preamp.unwrap_or(self.player.equalizer().preamp_db());
        let sw = (pi.width() - 68.).max(60.);
        let pr = ui.in_rect("ae-pre-slider", sub(pi, 0., 24., sw, 24.), |ui| {
            ui.add(
                Slider::new(&mut pre_val, -24.0..=12.0)
                    .width(sw)
                    .scale(0.56)
                    .step(0.5)
                    .tint(ENHANCER_GREEN)
                    .track_color(Color::white(0.16)),
            )
        });
        if pr.changed() {
            self.extra.eq_preamp = Some(pre_val);
            self.extra.edited();
            persist = true;
        }
        right(
            ui,
            sub(pi, pi.width() - 60., 24., 60., 24.),
            &format!("{pre_val:+.1} dB"),
            12.5,
            Weight::Medium,
            WHITE,
        );

        // Equalizer horizontal bands (±12 dB) — Basic (6) / Pro (12) + Reset
        let eq_hdr = row(ui, 30.);
        text(
            ui,
            sub(eq_hdr, 0., 0., 180., 30.),
            if ru { "Эквалайзер (±12 дБ)" } else { "Equalizer (±12 dB)" },
            14.,
            Weight::Bold,
            WHITE,
        );
        let mut pro_idx = usize::from(self.extra.eq_pro);
        let mode_lbls = [if ru { "6 полос" } else { "6-band" }, if ru { "12 полос" } else { "12-band" }];
        if ui
            .in_rect("ae-eq-mode", sub(eq_hdr, w - 236., 0., 144., 28.), |ui| {
                ui.add(Segmented::new(&mut pro_idx, &mode_lbls).width(144.))
            })
            .changed()
        {
            self.extra.eq_pro = pro_idx == 1;
            self.extra.eq_name = None;
            persist = true;
        }
        if pill(
            ui,
            "ae-eq-reset",
            sub(eq_hdr, w - 84., 0., 84., 28.),
            if ru { "Сбросить" } else { "Reset" },
            None,
            false,
        ) {
            self.extra.preset(0);
            self.extra.kuro_bass_boost = 0.;
            self.v.eq.last_eq = None;
            persist = true;
        }

        let indices: &[usize] = if self.extra.eq_pro {
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
        } else {
            &BASIC
        };
        let detail_indices: [usize; 6] = [0, 2, 4, 6, 9, 10];
        let band_box = row(ui, indices.len() as f32 * 28. + 18.);
        ui.painter().fill(band_box, 12., Color::white(0.045));
        let bi = band_box.shrink2(vec2(12., 9.));
        for (row_i, &band_idx) in indices.iter().enumerate() {
            let r = sub(bi, 0., row_i as f32 * 28., bi.width(), 26.);
            text(ui, sub(r, 0., 0., 56., 26.), BAND_LABELS[band_idx], 12., Weight::Medium, MUTED);
            let mut v = self.extra.eq_config().gains[band_idx];
            let s_w = (r.width() - 120.).max(60.);
            let sr = ui.in_rect(("ae-band", band_idx), sub(r, 58., 1., s_w, 24.), |ui| {
                ui.add(
                    Slider::new(&mut v, -EQ_MAX_DB..=EQ_MAX_DB)
                        .width(s_w)
                        .scale(0.54)
                        .step(0.1)
                        .tint(ENHANCER_GREEN)
                        .track_color(Color::white(0.16)),
                )
            });
            if sr.changed() {
                let clamped = (v * 10.).round() / 10.;
                if let Some(j) = BASIC.iter().position(|x| *x == band_idx) {
                    self.extra.eq_gains[j] = clamped;
                } else if let Some(j) = detail_indices.iter().position(|x| *x == band_idx) {
                    self.extra.eq_detail[j] = clamped;
                }
                self.extra.edited();
                persist = true;
            }
            let val_rect = sub(r, r.width() - 56., 0., 56., 26.);
            let (vr, _) = ui_kit::hit(ui, ("ae-band-rst", band_idx), val_rect, BAND_LABELS[band_idx]);
            right(
                ui,
                val_rect,
                &format!("{v:+.1}"),
                12.5,
                Weight::Semibold,
                if v.abs() > 0.05 { WHITE } else { MUTED },
            );
            if vr.clicked() {
                if let Some(j) = BASIC.iter().position(|x| *x == band_idx) {
                    self.extra.eq_gains[j] = 0.;
                } else if let Some(j) = detail_indices.iter().position(|x| *x == band_idx) {
                    self.extra.eq_detail[j] = 0.;
                }
                self.extra.edited();
                persist = true;
            }
        }

        // Bass Boost card
        let bb_card = row(ui, 64.);
        ui.painter().fill(bb_card, 12., Color::white(0.045));
        let bbi = bb_card.shrink(12.);
        text(
            ui,
            sub(bbi, 0., 0., 160., 18.),
            if ru { "Бас-буст (Bass Boost)" } else { "Bass Boost" },
            13.5,
            Weight::Bold,
            WHITE,
        );
        let mut bb = self.extra.kuro_bass_boost.clamp(0., 6.);
        let bsw = (bbi.width() - 68.).max(60.);
        let bbr = ui.in_rect("ae-bass-slider", sub(bbi, 0., 22., bsw, 24.), |ui| {
            ui.add(
                Slider::new(&mut bb, 0.0..=6.0)
                    .width(bsw)
                    .scale(0.56)
                    .step(0.5)
                    .tint(ENHANCER_GREEN)
                    .track_color(Color::white(0.16)),
            )
        });
        if bbr.changed() {
            self.extra.kuro_bass_boost = bb;
            self.v.eq.last_eq = None;
            persist = true;
        }
        right(
            ui,
            sub(bbi, bbi.width() - 60., 22., 60., 24.),
            &format!("+{bb:.1} dB"),
            12.5,
            Weight::Semibold,
            if bb > 0.05 { ENHANCER_GREEN } else { MUTED },
        );

        // Effect picker row
        let fx_row = row(ui, 38.);
        text(ui, sub(fx_row, 0., 0., 110., 36.), tr("Effect"), 13.5, Weight::Bold, WHITE);
        let mut effect = EqEffect::from_index(self.extra.eq_effect as usize).index();
        let effect_names: Vec<&str> = EqEffect::ALL.iter().map(|e| tr(e.label())).collect();
        if crate::equalizer::picker(ui, "ae-fx-pick", sub(fx_row, 114., 1., 190., 34.), &mut effect, &effect_names) {
            self.extra.eq_effect = effect as u8;
            persist = true;
        }

        if before_profile != self.extra.profile() {
            self.player.equalizer().configure(self.extra.eq_config());
            self.v.eq.last_eq = None;
        }
        if persist {
            self.save();
        }
    }

    /// Tabbed Spicy Lyrics settings modal matching the Spicetify extension layout
    /// (Lyrics, Background, Playback, Interface, Advanced).
    /// Returns `true` if the user clicked the shortcut to switch to `[SLT]` Translator settings.
    fn modal_spicy_lyrics_tabbed(&mut self, ui: &mut Ui, ru: bool, body_h: f32) -> bool {
        let mut open_slt = false;
        let full = row(ui, body_h);
        let nav_w = 172f32.min(full.width() * 0.32);
        let nav_rect = rect(full.left(), full.top(), nav_w, full.height());
        let content_rect = rect(
            full.left() + nav_w + 16.,
            full.top(),
            (full.width() - nav_w - 16.).max(200.),
            full.height(),
        );

        let tabs: [(Icon, &str, &str); 5] = [
            (Icon::Lyrics, "Lyrics", "Текст"),
            (Icon::Palette, "Background", "Фон"),
            (Icon::Play, "Playback", "Воспроизведение"),
            (Icon::Layers, "Interface", "Интерфейс"),
            (Icon::Gear, "Advanced", "Дополнительно"),
        ];

        // Subtle divider between sidebar tabs and settings content
        ui.painter().fill(
            rect(nav_rect.right() + 7., full.top() + 4., 1., full.height() - 8.),
            0.,
            Color::white(0.08),
        );

        ui.in_rect("sl-nav", nav_rect, |ui| {
            ui.spacing = 4.;
            for (idx, (ic, en, ru_l)) in tabs.iter().enumerate() {
                let lbl = if ru { *ru_l } else { *en };
                let r = row(ui, 34.);
                let active = self.v.kuro_spicy_tab == idx;
                let (resp, h) = ui_kit::hit(ui, ("sl-tab", idx), r, lbl);
                let bg = if active {
                    Color::white(0.14)
                } else {
                    Color::white(0.06 * h)
                };
                if active || h > 0.01 {
                    ui.painter().fill(r, 10., bg);
                }
                let col = if active { WHITE } else { Color::white(0.68 + 0.24 * h) };
                ui.painter().icon(vec2(r.left() + 18., r.center().y), 15., *ic, col);
                text(ui, sub(r, 34., 0., r.width() - 40., r.height()), lbl, 13., Weight::Semibold, col);
                if resp.clicked() {
                    self.v.kuro_spicy_tab = idx;
                }
            }
            let rem = (ui.available_height() - 42.).max(8.);
            ui.space(rem);
            let btn = row(ui, 36.);
            if pill(
                ui,
                "sl-nav-slt",
                btn,
                if ru { "[SLT] Переводчик" } else { "[SLT] Translator" },
                Some(Icon::Sparkles),
                self.extra.kuro_slt_enabled,
            ) {
                open_slt = true;
            }
        });

        ui.in_rect("sl-content", content_rect, |ui| {
            ScrollArea::new()
                .id("kuro-modal-sl")
                .height(content_rect.height())
                .show(ui, |ui| {
                    ui.spacing = 12.;
                    let w = ui.available_width();
                    let switch_row = |ui: &mut Ui, key: &'static str, title: &str, subtitle: &str, val: &mut bool| -> bool {
                        let card = row(ui, if subtitle.is_empty() { 44. } else { 58. });
                        ui.painter().fill(card, 12., Color::white(0.045));
                        let ci = card.shrink2(vec2(12., 8.));
                        let tx_w = (ci.width() - 60.).max(80.);
                        if subtitle.is_empty() {
                            text(ui, sub(ci, 0., 0., tx_w, ci.height()), title, 13.5, Weight::Semibold, WHITE);
                        } else {
                            text(ui, sub(ci, 0., 0., tx_w, 20.), title, 13.5, Weight::Semibold, WHITE);
                            text(ui, sub(ci, 0., 21., tx_w, 18.), subtitle, 12., Weight::Regular, MUTED);
                        }
                        ui.in_rect(key, sub(ci, ci.width() - 50., (ci.height() - 26.) * 0.5, 50., 26.), |ui| {
                            ui.add(Toggle::new(val).scale(0.82).tint(accent_color()))
                        })
                        .changed()
                    };

                    match self.v.kuro_spicy_tab {
                        // Tab 0: Lyrics (size slider, animation mode, alignment, fade away, romanization, furigana)
                        0 => {
                            let sz_card = row(ui, 72.);
                            ui.painter().fill(sz_card, 12., Color::white(0.045));
                            let si = sz_card.shrink(12.);
                            let pct = (self.extra.kuro_lyrics_scale.clamp(0.5, 1.5) * 100.).round() as i32;
                            text(
                                ui,
                                sub(si, 0., 0., si.width() - 70., 20.),
                                if ru { "Масштаб текста (Lyrics Size)" } else { "Lyrics Size" },
                                13.5,
                                Weight::Semibold,
                                WHITE,
                            );
                            right(ui, sub(si, si.width() - 64., 0., 64., 20.), &format!("{pct}%"), 13., Weight::Bold, ENHANCER_GREEN);
                            let mut sc = self.extra.kuro_lyrics_scale.clamp(0.5, 1.5);
                            let sw = si.width();
                            if ui
                                .in_rect("sl-scale", sub(si, 0., 24., sw, 24.), |ui| {
                                    ui.add(
                                        Slider::new(&mut sc, 0.5..=1.5)
                                            .width(sw)
                                            .scale(0.56)
                                            .step(0.05)
                                            .tint(accent_color())
                                            .track_color(Color::white(0.18)),
                                    )
                                })
                                .changed()
                            {
                                self.extra.kuro_lyrics_scale = sc;
                                self.save();
                            }

                            let r = row(ui, 44.);
                            ui.painter().fill(r, 12., Color::white(0.045));
                            let ri = r.shrink2(vec2(12., 5.));
                            text(ui, sub(ri, 0., 0., ri.width() * 0.45, ri.height()), if ru { "Режим анимации" } else { "Animation mode" }, 13.5, Weight::Semibold, WHITE);
                            let modes = [LyricMode::Word, LyricMode::Fill, LyricMode::Line];
                            let labels = if ru {
                                ["По словам (Караоке)", "Плавная заливка", "По строкам"]
                            } else {
                                ["Word-by-Word", "Smooth Fill", "Line-by-Line"]
                            };
                            let mut idx = modes.iter().position(|m| *m == self.extra.lyric_mode).unwrap_or(0);
                            if crate::equalizer::picker(ui, "sl-mode", sub(ri, ri.width() * 0.47, 0., ri.width() * 0.53, ri.height()), &mut idx, &labels) {
                                self.extra.lyric_mode = modes[idx];
                                self.save();
                            }

                            let r = row(ui, 44.);
                            ui.painter().fill(r, 12., Color::white(0.045));
                            let ri = r.shrink2(vec2(12., 6.));
                            text(ui, sub(ri, 0., 0., ri.width() * 0.45, ri.height()), if ru { "Выравнивание текста" } else { "Lyrics alignment" }, 13.5, Weight::Semibold, WHITE);
                            let al_lbls = if ru { ["Слева (Spicy)", "По центру"] } else { ["Left (Spicy)", "Centered"] };
                            let mut al_idx = usize::from(!self.extra.kuro_lyrics_left);
                            if ui
                                .in_rect("sl-align", sub(ri, ri.width() * 0.47, 0., ri.width() * 0.53, ri.height()), |ui| {
                                    ui.add(Segmented::new(&mut al_idx, &al_lbls).width(ri.width() * 0.53))
                                })
                                .changed()
                            {
                                self.extra.kuro_lyrics_left = al_idx == 0;
                                self.save();
                            }

                            let mut fade = self.extra.kuro_lyrics_fade_sung;
                            if switch_row(
                                ui,
                                "sl-fade",
                                if ru { "Приглушать пропетые строки (Fade Away)" } else { "Fade Away Previous Lines" },
                                if ru { "Уже прозвучавшие строки мягко уходят в тень" } else { "Softly dims lines after they are sung" },
                                &mut fade,
                            ) {
                                self.extra.kuro_lyrics_fade_sung = fade;
                                self.save();
                            }

                            let mut rom = self.extra.lyric_latin;
                            if switch_row(
                                ui,
                                "sl-rom",
                                if ru { "Романизация (CJK → латиница)" } else { "Romanization (CJK → Latin)" },
                                if ru { "Показывать японские, корейские и китайские песни латиницей" } else { "Convert Japanese, Korean and Chinese lyrics to Latin letters" },
                                &mut rom,
                            ) {
                                self.extra.lyric_latin = rom;
                                self.save();
                            }

                            let mut rom_rep = self.extra.kuro_romanize_replace;
                            if switch_row(
                                ui,
                                "sl-rom-rep",
                                if ru { "Латиница заменяет оригинал" } else { "Romanization replaces original" },
                                if ru { "Заменяет иероглифы латиницей вместо дублирования снизу" } else { "Replaces CJK text with Latin instead of showing it below" },
                                &mut rom_rep,
                            ) {
                                self.extra.kuro_romanize_replace = rom_rep;
                                self.save();
                            }

                            let mut furi = !self.extra.no_furigana;
                            if switch_row(
                                ui,
                                "sl-furi",
                                if ru { "Фуригана (подсказки над кандзи)" } else { "Furigana (above kanji)" },
                                if ru { "Отображает чтение каной над японскими иероглифами" } else { "Shows kana readings above Japanese kanji" },
                                &mut furi,
                            ) {
                                self.extra.no_furigana = !furi;
                                self.save();
                            }
                        }

                        // Tab 1: Background (Dynamic Canvas, Static Cover, Solid Color, Now Playing Animated BG)
                        1 => {
                            let r = row(ui, 54.);
                            ui.painter().fill(r, 12., Color::white(0.045));
                            let ri = r.shrink2(vec2(12., 10.));
                            text(
                                ui,
                                sub(ri, 0., 0., ri.width() * 0.44, ri.height()),
                                if ru { "Фон окна текста" } else { "Lyrics Background" },
                                13.5,
                                Weight::Semibold,
                                WHITE,
                            );
                            let bg_labels = if ru {
                                [
                                    "Dynamic (Анимация обложки)",
                                    "Размытая обложка (Статика)",
                                    "Градиент цвета",
                                    "Как в теме",
                                ]
                            } else {
                                [
                                    "Dynamic (Canvas)",
                                    "Blurred Cover (Static)",
                                    "Solid Color",
                                    "Match theme",
                                ]
                            };
                            let mut bg_idx = (self.extra.kuro_lyrics_bg as usize).min(3);
                            if crate::equalizer::picker(
                                ui,
                                "sl-bg-mode",
                                sub(ri, ri.width() * 0.46, 0., ri.width() * 0.54, ri.height()),
                                &mut bg_idx,
                                &bg_labels,
                            ) {
                                self.extra.kuro_lyrics_bg = bg_idx as u8;
                                self.save();
                            }

                            let mut np_bg = self.extra.kuro_now_playing_anim_bg;
                            if switch_row(
                                ui,
                                "sl-np-bg",
                                if ru { "Анимированный фон в панели «Детали»" } else { "Now Playing Animated Background" },
                                if ru { "Мягкий движущийся фон из цветов обложки в правой боковой панели" } else { "Show dynamic blurred cover glow in the right Details sidebar" },
                                &mut np_bg,
                            ) {
                                self.extra.kuro_now_playing_anim_bg = np_bg;
                                self.save();
                            }
                        }

                        // Tab 2: Playback (Sync Delay slider, Smooth animations)
                        2 => {
                            let card = row(ui, 76.);
                            ui.painter().fill(card, 12., Color::white(0.045));
                            let ci = card.shrink(12.);
                            text(
                                ui,
                                sub(ci, 0., 0., ci.width() - 80., 20.),
                                if ru { "Смещение синхронизации (Global Delay)" } else { "Global Sync Offset" },
                                13.5,
                                Weight::Semibold,
                                WHITE,
                            );
                            right(ui, sub(ci, ci.width() - 74., 0., 74., 20.), &format!("{:+} ms", self.extra.offset), 13., Weight::Bold, WHITE);
                            let mut off = self.extra.offset as f32;
                            let sw = ci.width();
                            if ui
                                .in_rect("sl-offset", sub(ci, 0., 26., sw, 26.), |ui| {
                                    ui.add(
                                        Slider::new(&mut off, -500.0..=500.0)
                                            .width(sw)
                                            .scale(0.58)
                                            .step(25.)
                                            .tint(accent_color())
                                            .track_color(Color::white(0.18)),
                                    )
                                })
                                .changed()
                            {
                                self.extra.offset = off.round() as i32;
                                self.save();
                            }

                            let mut smooth = !self.extra.reduce;
                            if switch_row(
                                ui,
                                "sl-smooth",
                                if ru { "Плавная прокрутка и караоке-анимации" } else { "Smooth Scrolling & Animations" },
                                if ru { "Отключите для экономии ресурсов на слабых ПК" } else { "Disable to reduce GPU and CPU motion work" },
                                &mut smooth,
                            ) {
                                self.extra.reduce = !smooth;
                                self.save();
                            }
                        }

                        // Tab 3: Interface (Cinema split cover, Full-bleed Canvas, Floating toolbar)
                        3 => {
                            let mut cinema = self.extra.kuro_lyrics_cinema;
                            if switch_row(
                                ui,
                                "sl-cinema",
                                if ru { "Режим с обложкой слева (Cinema View)" } else { "Cinema Split View (Cover on Left)" },
                                if ru { "Показывает крупную обложку/Canvas и название трека слева от текста" } else { "Display large cover/Canvas and track info next to lyrics" },
                                &mut cinema,
                            ) {
                                self.extra.kuro_lyrics_cinema = cinema;
                                self.save();
                            }

                            let mut full_canvas = self.extra.kuro_canvas_full_bleed;
                            if switch_row(
                                ui,
                                "sl-full-canvas",
                                if ru { "Canvas на всю верхнюю часть панели «Детали»" } else { "Full-bleed Canvas in Now Playing" },
                                if ru { "Как в Spotify: вертикальное видео заполняет всю шапку боковой панели" } else { "Portrait Canvas fills the entire upper Now Playing sidebar like Spotify" },
                                &mut full_canvas,
                            ) {
                                self.extra.kuro_canvas_full_bleed = full_canvas;
                                self.save();
                            }

                            let mut bar_on = self.extra.kuro_lyrics_toolbar;
                            if switch_row(
                                ui,
                                "sl-toolbar",
                                if ru { "Плавающая панель управления сверху" } else { "Show Floating Lyrics Toolbar" },
                                if ru { "Кнопки перевода, режима, копирования и настроек поверх текста" } else { "Quick translate, mode, copy, and settings pill above lyrics" },
                                &mut bar_on,
                            ) {
                                self.extra.kuro_lyrics_toolbar = bar_on;
                                self.save();
                            }
                        }

                        // Tab 4: Advanced (Clear caches, Reset settings, Open SLT)
                        _ => {
                            let card1 = row(ui, 62.);
                            ui.painter().fill(card1, 12., Color::white(0.045));
                            let c1 = card1.shrink(12.);
                            text(
                                ui,
                                sub(c1, 0., 0., c1.width() - 130., 20.),
                                if ru { "Очистить кэш текстов песен" } else { "Clear Lyrics Cache" },
                                13.5,
                                Weight::Semibold,
                                WHITE,
                            );
                            text(
                                ui,
                                sub(c1, 0., 21., c1.width() - 130., 18.),
                                if ru { "Принудительно перезагрузит текст текущего трека" } else { "Forces lyrics to reload on the current track" },
                                12.,
                                Weight::Regular,
                                MUTED,
                            );
                            if pill(ui, "sl-clr-lyr", sub(c1, c1.width() - 116., 3., 116., 32.), if ru { "Очистить" } else { "Clear" }, Some(Icon::Trash), false) {
                                self.pages.retain(|k, _| !matches!(k, Route::Lyrics(_)));
                                self.v.readings.clear();
                                ui.ctx.toast(Some(Icon::Check), if ru { "Кэш текстов очищен" } else { "Lyrics cache cleared" });
                            }

                            let (cnt, bytes) = crate::kurotify_slt::slt_cache_stats();
                            let kb = (bytes + 1023) / 1024;
                            let card2 = row(ui, 62.);
                            ui.painter().fill(card2, 12., Color::white(0.045));
                            let c2 = card2.shrink(12.);
                            text(
                                ui,
                                sub(c2, 0., 0., c2.width() - 130., 20.),
                                if ru { "Очистить кэш переводов [SLT]" } else { "Clear [SLT] Translation Cache" },
                                13.5,
                                Weight::Semibold,
                                WHITE,
                            );
                            text(
                                ui,
                                sub(c2, 0., 21., c2.width() - 130., 18.),
                                &if ru { format!("{cnt} треков ({kb} КБ)") } else { format!("{cnt} tracks ({kb} KB)") },
                                12.,
                                Weight::Regular,
                                MUTED,
                            );
                            if pill(ui, "sl-clr-slt", sub(c2, c2.width() - 116., 3., 116., 32.), if ru { "Очистить" } else { "Clear" }, Some(Icon::Trash), false) {
                                let removed = crate::kurotify_slt::clear_slt_cache();
                                self.v.kuro_translations.clear();
                                self.v.kuro_slt_error = None;
                                ui.ctx.toast(
                                    Some(Icon::Check),
                                    if ru { format!("Кэш переводов очищен ({removed})") } else { format!("Translation cache cleared ({removed})") },
                                );
                            }

                            let card3 = row(ui, 62.);
                            ui.painter().fill(card3, 12., Color::white(0.045));
                            let c3 = card3.shrink(12.);
                            text(
                                ui,
                                sub(c3, 0., 0., c3.width() - 130., 20.),
                                if ru { "Сбросить настройки Spicy Lyrics" } else { "Reset Spicy Lyrics Settings" },
                                13.5,
                                Weight::Semibold,
                                WHITE,
                            );
                            text(
                                ui,
                                sub(c3, 0., 21., c3.width() - 130., 18.),
                                if ru { "Вернуть стандартный масштаб, фон и анимации" } else { "Restore default size, background, and animations" },
                                12.,
                                Weight::Regular,
                                MUTED,
                            );
                            if pill(ui, "sl-reset", sub(c3, c3.width() - 116., 3., 116., 32.), if ru { "Сбросить" } else { "Reset" }, Some(Icon::Refresh), false) {
                                self.extra.lyric_mode = LyricMode::Word;
                                self.extra.lyric_size = 1;
                                self.extra.kuro_lyrics_scale = 1.0;
                                self.extra.kuro_lyrics_bg = 0;
                                self.extra.kuro_lyrics_left = true;
                                self.extra.kuro_lyrics_fade_sung = true;
                                self.extra.kuro_romanize_replace = true;
                                self.extra.kuro_lyrics_cinema = false;
                                self.extra.kuro_lyrics_toolbar = true;
                                self.extra.kuro_now_playing_anim_bg = true;
                                self.extra.kuro_canvas_full_bleed = true;
                                self.extra.offset = 0;
                                self.save();
                                ui.ctx.toast(Some(Icon::Check), if ru { "Настройки Spicy Lyrics сброшены" } else { "Spicy Lyrics settings reset" });
                            }

                            let _ = w;
                        }
                    }
                });
        });

        open_slt
    }

    fn modal_slt(&mut self, ui: &mut Ui, ru: bool) {
        use crate::kurotify_slt::SltProvider;
        let w = ui.available_width();

        let r = row(ui, 36.);
        let mut enabled = self.extra.kuro_slt_enabled;
        text(ui, sub(r, 0., 0., w - 60., 36.), if ru { "Перевод текстов в реальном времени" } else { "Real-time lyric translation" }, 14.5, Weight::Bold, WHITE);
        if ui.in_rect("slt-m-on", sub(r, w - 52., 4., 52., 28.), |ui| ui.add(Toggle::new(&mut enabled).scale(0.86).tint(ENHANCER_GREEN))).changed() {
            self.extra.kuro_slt_enabled = enabled;
            if enabled {
                if let Some(t) = &self.audio.now_playing {
                    self.v.kuro_slt_manual_uri = Some(t.uri.clone());
                }
            }
            self.save();
        }

        // Translation Provider selector (all 8 backends!)
        let prov_card = row(ui, 72.);
        ui.painter().fill(prov_card, 12., Color::white(0.05));
        let pi = prov_card.shrink(12.);
        text(
            ui,
            sub(pi, 0., 0., pi.width() * 0.42, 32.),
            if ru { "Провайдер перевода" } else { "Translation Provider" },
            13.5,
            Weight::Bold,
            WHITE,
        );
        let prov_labels: Vec<&str> = SltProvider::ALL.iter().map(|p| p.label(ru)).collect();
        let mut p_idx = SltProvider::ALL
            .iter()
            .position(|p| *p == self.extra.kuro_slt_provider)
            .unwrap_or(0);
        if crate::equalizer::picker(
            ui,
            "slt-m-prov",
            sub(pi, pi.width() * 0.44, 0., pi.width() * 0.56, 32.),
            &mut p_idx,
            &prov_labels,
        ) {
            if let Some(&prov) = SltProvider::ALL.get(p_idx) {
                if self.extra.kuro_slt_provider != prov {
                    self.extra.kuro_slt_provider = prov;
                    let presets = prov.model_presets();
                    let cur = self.extra.kuro_slt_model.trim();
                    if !presets.iter().any(|(id, _)| *id == cur) {
                        self.extra.kuro_slt_model = prov.default_model().to_owned();
                    }
                    self.v.kuro_slt_custom_model = false;
                    self.v.kuro_slt_error = None;
                    self.v.kuro_slt_failed_key = None;
                    self.save();
                }
            }
        }
        let prov = self.extra.kuro_slt_provider;
        text(
            ui,
            sub(pi, 0., 34., pi.width(), 18.),
            prov.hint(ru),
            11.8,
            Weight::Regular,
            MUTED,
        );

        // Dynamic API key / Model (dropdown + optional custom) / Endpoint fields for non-Google providers
        if prov.shows_api_key() || prov.shows_model() || prov.shows_url() {
            let presets = prov.model_presets();
            let cur_model = self.extra.kuro_slt_model.trim();
            let preset_match = if cur_model.is_empty() {
                Some(0usize)
            } else {
                presets.iter().position(|(id, _)| *id == cur_model)
            };
            let show_custom_model = prov.shows_model()
                && (presets.is_empty() || self.v.kuro_slt_custom_model || preset_match.is_none());
            let rows_cnt = usize::from(prov.shows_api_key())
                + usize::from(prov.shows_model())
                + usize::from(show_custom_model && !presets.is_empty())
                + usize::from(prov.shows_url());
            let cfg_h = 22. + rows_cnt as f32 * 44. + if prov.shows_api_key() { 20. } else { 0. };
            let cfg_card = row(ui, cfg_h);
            ui.painter().fill(cfg_card, 12., Color::white(0.045));
            ui.painter().stroke(cfg_card, 12., 1., Color::white(0.08));
            let ci = cfg_card.shrink(12.);
            let mut y = 0f32;
            let lbl_w = 136f32;
            let fld_w = (ci.width() - lbl_w - 8.).max(120.);

            if prov.shows_api_key() {
                text(
                    ui,
                    sub(ci, 0., y, lbl_w, 34.),
                    if prov == SltProvider::LibreTranslate {
                        if ru { "API-ключ (опц.)" } else { "API Key (opt.)" }
                    } else if ru {
                        "API-ключ"
                    } else {
                        "API Key"
                    },
                    13.,
                    Weight::Medium,
                    WHITE,
                );
                let hint = if ru { "Вставьте API-ключ..." } else { "Paste API key..." };
                let resp = ui.in_rect("slt-m-key", sub(ci, lbl_w + 8., y, fld_w, 34.), |ui| {
                    ui.add(TextEdit::new(&mut self.extra.kuro_slt_api_key).password().hint(hint).width(fld_w))
                });
                self.v.editing |= resp.focused;
                if resp.changed {
                    self.v.kuro_slt_error = None;
                    self.v.kuro_slt_failed_key = None;
                    self.save();
                }
                y += 42.;
            }

            if prov.shows_model() {
                text(
                    ui,
                    sub(ci, 0., y, lbl_w, 34.),
                    if ru { "Модель" } else { "Model" },
                    13.,
                    Weight::Medium,
                    WHITE,
                );
                if !presets.is_empty() {
                    let custom_lbl = if ru { "Своя модель..." } else { "Custom model..." };
                    let mut opts: Vec<&str> = presets.iter().map(|(_, label)| *label).collect();
                    opts.push(custom_lbl);
                    let mut m_idx = if show_custom_model {
                        presets.len()
                    } else {
                        preset_match.unwrap_or(0)
                    };
                    let pick_key = format!("slt-m-model-{}", prov.id());
                    if crate::equalizer::picker(
                        ui,
                        &pick_key,
                        sub(ci, lbl_w + 8., y, fld_w, 34.),
                        &mut m_idx,
                        &opts,
                    ) {
                        if let Some((id, _)) = presets.get(m_idx) {
                            self.extra.kuro_slt_model = (*id).to_owned();
                            self.v.kuro_slt_custom_model = false;
                        } else {
                            self.v.kuro_slt_custom_model = true;
                        }
                        self.v.kuro_slt_error = None;
                        self.v.kuro_slt_failed_key = None;
                        self.save();
                    }
                    y += 42.;
                }
                if show_custom_model {
                    if !presets.is_empty() {
                        text(
                            ui,
                            sub(ci, 0., y, lbl_w, 34.),
                            if ru { "ID модели" } else { "Model ID" },
                            13.,
                            Weight::Medium,
                            MUTED,
                        );
                    }
                    let hint = prov.default_model();
                    let resp = ui.in_rect("slt-m-model", sub(ci, lbl_w + 8., y, fld_w, 34.), |ui| {
                        ui.add(TextEdit::new(&mut self.extra.kuro_slt_model).hint(hint).width(fld_w))
                    });
                    self.v.editing |= resp.focused;
                    if resp.changed {
                        self.v.kuro_slt_error = None;
                        self.v.kuro_slt_failed_key = None;
                        self.save();
                    }
                    y += 42.;
                }
            }

            if prov.shows_url() {
                text(
                    ui,
                    sub(ci, 0., y, lbl_w, 34.),
                    if ru { "URL эндпоинта" } else { "Endpoint URL" },
                    13.,
                    Weight::Medium,
                    WHITE,
                );
                let hint = prov.default_url();
                let resp = ui.in_rect("slt-m-url", sub(ci, lbl_w + 8., y, fld_w, 34.), |ui| {
                    ui.add(TextEdit::new(&mut self.extra.kuro_slt_endpoint).hint(hint).width(fld_w))
                });
                self.v.editing |= resp.focused;
                if resp.changed {
                    self.v.kuro_slt_error = None;
                    self.v.kuro_slt_failed_key = None;
                    self.save();
                }
                y += 42.;
            }

            if prov.shows_api_key() {
                text(
                    ui,
                    sub(ci, 0., y, ci.width(), 18.),
                    if ru {
                        "Ключ хранится только локально и никогда не попадает в резервные копии Syncify."
                    } else {
                        "Your API key stays local only and is never exported in Syncify backups."
                    },
                    11.5,
                    Weight::Regular,
                    MUTED,
                );
            }
        }

        // Last provider error banner (if any)
        if let Some(err) = self.v.kuro_slt_error.clone() {
            let er = row(ui, 42.);
            ui.painter().fill(er, 10., Color::hex(0xf59e0b).fade(0.14));
            ui.painter().stroke(er, 10., 1., Color::hex(0xf59e0b).fade(0.45));
            text(
                ui,
                er.shrink2(vec2(12., 4.)),
                &format!("⚠ {err}"),
                12.,
                Weight::Medium,
                Color::hex(0xfcd34d),
            );
        }

        // Translate current song immediately button (tests chosen provider & key live)
        if let Some(song) = self.audio.now_playing.clone() {
            let tr_row = row(ui, 36.);
            let lbl = if ru {
                format!("Перевести «{}» сейчас ({})", song.title, prov.short_name())
            } else {
                format!("Translate \"{}\" now ({})", song.title, prov.short_name())
            };
            if pill(ui, "slt-m-now", sub(tr_row, 0., 1., w, 34.), &lbl, Some(Icon::Sparkles), true) {
                self.extra.kuro_slt_enabled = true;
                self.v.kuro_slt_error = None;
                self.v.kuro_slt_failed_key = None;
                let target = crate::kurotify_slt::resolve_target_lang(&self.extra.kuro_slt_target, ru).to_owned();
                let tag = self.extra.slt_config().cache_tag();
                self.v.kuro_translations.remove(&(song.uri.clone(), target, tag));
                self.v.kuro_slt_manual_uri = Some(song.uri.clone());
                self.save();
                ui.ctx.toast(
                    Some(Icon::Sparkles),
                    if ru {
                        format!("Переводим через {}...", prov.short_name())
                    } else {
                        format!("Translating via {}...", prov.short_name())
                    },
                );
            }
        }

        let r = row(ui, 36.);
        text(ui, sub(r, 0., 0., w * 0.46, 36.), if ru { "Целевой язык" } else { "Target language" }, 13.5, Weight::Medium, WHITE);
        let labels: Vec<&str> = crate::kurotify_slt::SLT_TARGETS
            .iter()
            .map(|(_, en, ru_l)| if ru { *ru_l } else { *en })
            .collect();
        let mut idx = crate::kurotify_slt::SLT_TARGETS
            .iter()
            .position(|(code, _, _)| *code == self.extra.kuro_slt_target.as_str())
            .unwrap_or(0);
        if crate::equalizer::picker(ui, "slt-m-lang", sub(r, w * 0.48, 1., w * 0.52, 34.), &mut idx, &labels) {
            if let Some((code, _, _)) = crate::kurotify_slt::SLT_TARGETS.get(idx) {
                self.extra.kuro_slt_target = (*code).to_owned();
                self.save();
            }
        }

        let r = row(ui, 36.);
        text(ui, sub(r, 0., 0., w * 0.46, 36.), if ru { "Режим отображения" } else { "Display mode" }, 13.5, Weight::Medium, WHITE);
        let disp = if ru {
            ["Под строкой", "Заменять"]
        } else {
            ["Below line", "Replace"]
        };
        let mut d_idx = usize::from(self.extra.kuro_slt_replace);
        if ui
            .in_rect("slt-m-disp", sub(r, w * 0.48, 2., w * 0.52, 32.), |ui| {
                ui.add(Segmented::new(&mut d_idx, &disp).width(w * 0.52))
            })
            .changed()
        {
            self.extra.kuro_slt_replace = d_idx == 1;
            self.save();
        }

        let r = row(ui, 34.);
        let mut auto = self.extra.kuro_slt_auto;
        text(ui, sub(r, 0., 0., w - 60., 34.), if ru { "Автоперевод при смене трека" } else { "Auto-translate on song change" }, 13.5, Weight::Medium, WHITE);
        if ui.in_rect("slt-m-auto", sub(r, w - 52., 3., 52., 28.), |ui| ui.add(Toggle::new(&mut auto).scale(0.84).tint(accent_color()))).changed() {
            self.extra.kuro_slt_auto = auto;
            self.save();
        }

        let r = row(ui, 34.);
        let mut skip = self.extra.kuro_slt_skip_native;
        text(ui, sub(r, 0., 0., w - 60., 34.), if ru { "Не переводить родной язык (RU/UK)" } else { "Skip lyrics already in target language" }, 13.5, Weight::Medium, WHITE);
        if ui.in_rect("slt-m-skip", sub(r, w - 52., 3., 52., 28.), |ui| ui.add(Toggle::new(&mut skip).scale(0.84).tint(accent_color()))).changed() {
            self.extra.kuro_slt_skip_native = skip;
            self.save();
        }

        ui.space(4.);
        let (cnt, bytes) = crate::kurotify_slt::slt_cache_stats();
        let kb = (bytes + 1023) / 1024;
        let c_card = row(ui, 68.);
        ui.painter().fill(c_card, 12., Color::white(0.05));
        let ci = c_card.shrink(12.);
        text(
            ui,
            sub(ci, 0., 0., ci.width() - 140., 22.),
            if ru { "Локальный кэш переводов" } else { "Local translation cache" },
            13.5,
            Weight::Bold,
            WHITE,
        );
        text(
            ui,
            sub(ci, 0., 24., ci.width() - 140., 20.),
            &if ru {
                format!("{cnt} треков сохранено ({kb} КБ)")
            } else {
                format!("{cnt} tracks cached ({kb} KB)")
            },
            12.5,
            Weight::Regular,
            MUTED,
        );
        if pill(
            ui,
            "slt-m-clear",
            sub(ci, ci.width() - 128., 6., 128., 32.),
            if ru { "Очистить кэш" } else { "Clear cache" },
            Some(Icon::Trash),
            false,
        ) {
            let removed = crate::kurotify_slt::clear_slt_cache();
            self.v.kuro_translations.clear();
            self.v.kuro_slt_error = None;
            ui.ctx.toast(
                Some(Icon::Check),
                if ru {
                    format!("Кэш переводов очищен ({removed})")
                } else {
                    format!("Translation cache cleared ({removed})")
                },
            );
        }
    }

    fn modal_syncify(&mut self, ui: &mut Ui, ru: bool) {
        let w = ui.available_width();
        let st_card = row(ui, 68.);
        ui.painter().fill(st_card, 14., ENHANCER_GREEN.fade(0.10));
        ui.painter().stroke(st_card, 14., 1., ENHANCER_GREEN.fade(0.40));
        let si = st_card.shrink(14.);
        text(
            ui,
            sub(si, 0., 0., si.width(), 22.),
            if ru { "Резервное копирование настроек Kurotify" } else { "Kurotify Settings Snapshot" },
            14.5,
            Weight::Bold,
            WHITE,
        );
        text(
            ui,
            sub(si, 0., 24., si.width(), 20.),
            &crate::kurotify_slt::backup_status(ru),
            12.5,
            Weight::Medium,
            ENHANCER_GREEN,
        );

        let desc = row(ui, 42.);
        let l = clamp(
            ui,
            if ru {
                "Сохраняет Liquid Glass, Spicy Lyrics, SLT, Audio Enhancer (±12 дБ, пресеты и EQ треков) и переключатели плагинов. Токены и аккаунт не включаются."
            } else {
                "Backs up Liquid Glass, Spicy Lyrics, SLT, Audio Enhancer (±12 dB, presets & per-track EQ) and plugin toggles. Account tokens are never included."
            },
            12.5,
            Weight::Regular,
            w,
            3,
        );
        ui.painter().text(desc.min, &l, MUTED);

        let btns = row(ui, 40.);
        let half = (w - 10.) * 0.5;
        if pill(
            ui,
            "sync-m-export",
            sub(btns, 0., 2., half, 36.),
            if ru { "Создать снимок (JSON)" } else { "Create Snapshot (JSON)" },
            Some(Icon::Copy),
            true,
        ) {
            self.kuro_syncify_export(ui.ctx);
        }
        if pill(
            ui,
            "sync-m-import",
            sub(btns, half + 10., 2., half, 36.),
            if ru { "Восстановить снимок" } else { "Restore Snapshot" },
            Some(Icon::Download),
            false,
        ) {
            self.kuro_syncify_import(ui.ctx);
        }
    }

    /// Exports Kurotify settings snapshot to `kurotify-backup.json` and copies JSON to clipboard.
    pub fn kuro_syncify_export(&self, ctx: &mut Context) {
        let ru = i18n::current() == Language::Russian;
        let e = &self.extra;
        let glasses: std::collections::BTreeMap<_, _> =
            ["liquid-glass", "spotify", "apple-music", "mono", "signal", "tidal", "aurora"]
                .into_iter()
                .filter_map(|k| e.glasses.get(k).map(|v| (k, v)))
                .collect();
        let mut settings = serde_json::Map::new();
        let mut put = |k: &str, v: serde_json::Value| {
            settings.insert(k.to_owned(), v);
        };
        put("language", serde_json::json!(e.language));
        put("skin", serde_json::json!(e.skin));
        put("appearance", serde_json::json!(e.appearance));
        put("reduce", serde_json::json!(e.reduce));
        put("compact", serde_json::json!(e.compact));
        put("canvas", serde_json::json!(e.canvas));
        put("eco", serde_json::json!(e.eco));
        put("fps_limit", serde_json::json!(e.fps_limit));
        put("library_view", serde_json::json!(e.library_view));
        put("library_sort", serde_json::json!(e.library_sort));
        put("lyric_mode", serde_json::json!(e.lyric_mode));
        put("lyric_latin", serde_json::json!(e.lyric_latin));
        put("no_furigana", serde_json::json!(e.no_furigana));
        put("lyric_size", serde_json::json!(e.lyric_size));
        put("offset", serde_json::json!(e.offset));
        put("zoom", serde_json::json!(e.zoom));
        put("eq_enabled", serde_json::json!(e.eq_enabled));
        put("eq_pro", serde_json::json!(e.eq_pro));
        put("eq_gains", serde_json::json!(e.eq_gains));
        put("eq_detail", serde_json::json!(e.eq_detail));
        put("eq_effect", serde_json::json!(e.eq_effect));
        put("eq_saved", serde_json::json!(e.eq_saved));
        put("kuro_auto_genre", serde_json::json!(e.kuro_auto_genre));
        put("kuro_auto_eq_notify", serde_json::json!(e.kuro_auto_eq_notify));
        put("kuro_track_eq", serde_json::json!(e.kuro_track_eq));
        put("kuro_bass_boost", serde_json::json!(e.kuro_bass_boost));
        put("kuro_island", serde_json::json!(e.kuro_island));
        put("kuro_release_date", serde_json::json!(e.kuro_release_date));
        put("kuro_slt_enabled", serde_json::json!(e.kuro_slt_enabled));
        put("kuro_slt_provider", serde_json::json!(e.kuro_slt_provider));
        put("kuro_slt_model", serde_json::json!(e.kuro_slt_model));
        put("kuro_slt_endpoint", serde_json::json!(e.kuro_slt_endpoint));
        put("kuro_slt_target", serde_json::json!(e.kuro_slt_target));
        put("kuro_slt_replace", serde_json::json!(e.kuro_slt_replace));
        put("kuro_slt_auto", serde_json::json!(e.kuro_slt_auto));
        put("kuro_slt_skip_native", serde_json::json!(e.kuro_slt_skip_native));
        put("kuro_lyrics_fade_sung", serde_json::json!(e.kuro_lyrics_fade_sung));
        put("kuro_romanize_replace", serde_json::json!(e.kuro_romanize_replace));
        put("kuro_lyrics_bg", serde_json::json!(e.kuro_lyrics_bg));
        put("kuro_lyrics_scale", serde_json::json!(e.kuro_lyrics_scale));
        put("kuro_lyrics_left", serde_json::json!(e.kuro_lyrics_left));
        put("kuro_lyrics_cinema", serde_json::json!(e.kuro_lyrics_cinema));
        put("kuro_lyrics_toolbar", serde_json::json!(e.kuro_lyrics_toolbar));
        put("kuro_now_playing_anim_bg", serde_json::json!(e.kuro_now_playing_anim_bg));
        put("kuro_canvas_full_bleed", serde_json::json!(e.kuro_canvas_full_bleed));
        put("kuro_true_shuffle", serde_json::json!(e.kuro_true_shuffle));
        put("theme_settings", serde_json::json!(e.theme_settings));
        put("glasses", serde_json::json!(glasses));
        let capsule = serde_json::json!({
            "format": "kurotify.preferences.v1",
            "settings": settings
        });
        let pretty = serde_json::to_string_pretty(&capsule).unwrap_or_default();
        let path = crate::kurotify_slt::backup_file_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let saved = std::fs::write(&path, &pretty).is_ok();
        ctx.copy_text(pretty);
        ctx.toast(
            Some(Icon::Check),
            if saved {
                if ru {
                    "Снимок сохранён в kurotify-backup.json и скопирован"
                } else {
                    "Snapshot saved to kurotify-backup.json and copied"
                }
            } else if ru {
                "Настройки скопированы в буфер"
            } else {
                "Settings copied to clipboard"
            },
        );
    }

    /// Restores Kurotify settings snapshot from `kurotify-backup.json`.
    pub fn kuro_syncify_import(&mut self, ctx: &mut Context) {
        let ru = i18n::current() == Language::Russian;
        let path = crate::kurotify_slt::backup_file_path();
        let ok = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .filter(|v| v.get("format").and_then(|f| f.as_str()) == Some("kurotify.preferences.v1"))
            .and_then(|v| v.get("settings").cloned())
            .map(|s| {
                let e = &mut self.extra;
                if let Some(v) = s.get("language").and_then(|x| serde_json::from_value(x.clone()).ok()) {
                    e.language = Some(v);
                    i18n::set(v);
                }
                if let Some(v) = s.get("reduce").and_then(|x| x.as_bool()) { e.reduce = v; }
                if let Some(v) = s.get("compact").and_then(|x| x.as_bool()) { e.compact = v; }
                if let Some(v) = s.get("canvas").and_then(|x| x.as_bool()) { e.canvas = v; }
                if let Some(v) = s.get("eco").and_then(|x| x.as_bool()) { e.eco = v; }
                if let Some(v) = s.get("lyric_mode").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.lyric_mode = v; }
                if let Some(v) = s.get("lyric_latin").and_then(|x| x.as_bool()) { e.lyric_latin = v; }
                if let Some(v) = s.get("no_furigana").and_then(|x| x.as_bool()) { e.no_furigana = v; }
                if let Some(v) = s.get("lyric_size").and_then(|x| x.as_u64()) { e.lyric_size = (v as usize).min(2); }
                if let Some(v) = s.get("offset").and_then(|x| x.as_i64()) { e.offset = (v as i32).clamp(-500, 500); }
                if let Some(v) = s.get("zoom").and_then(|x| x.as_i64()) { e.zoom = (v as i8).clamp(-ZOOM_STEPS, ZOOM_STEPS); }
                if let Some(v) = s.get("eq_enabled").and_then(|x| x.as_bool()) { e.eq_enabled = v; }
                if let Some(v) = s.get("eq_pro").and_then(|x| x.as_bool()) { e.eq_pro = v; }
                if let Some(v) = s.get("eq_gains").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.eq_gains = v; }
                if let Some(v) = s.get("eq_detail").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.eq_detail = v; }
                if let Some(v) = s.get("eq_effect").and_then(|x| x.as_u64()) { e.eq_effect = v.min(255) as u8; }
                if let Some(v) = s.get("eq_saved").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.eq_saved = v; }
                if let Some(v) = s.get("kuro_auto_genre").and_then(|x| x.as_bool()) { e.kuro_auto_genre = v; }
                if let Some(v) = s.get("kuro_auto_eq_notify").and_then(|x| x.as_bool()) { e.kuro_auto_eq_notify = v; }
                if let Some(v) = s.get("kuro_track_eq").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.kuro_track_eq = v; }
                if let Some(v) = s.get("kuro_bass_boost").and_then(|x| x.as_f64()) { e.kuro_bass_boost = (v as f32).clamp(0., 6.); }
                if let Some(v) = s.get("kuro_island").and_then(|x| x.as_bool()) { e.kuro_island = v; }
                if let Some(v) = s.get("kuro_release_date").and_then(|x| x.as_bool()) { e.kuro_release_date = v; }
                if let Some(v) = s.get("kuro_slt_enabled").and_then(|x| x.as_bool()) { e.kuro_slt_enabled = v; }
                if let Some(v) = s.get("kuro_slt_provider").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.kuro_slt_provider = v; }
                if let Some(v) = s.get("kuro_slt_model").and_then(|x| x.as_str()) { e.kuro_slt_model = v.to_owned(); }
                if let Some(v) = s.get("kuro_slt_endpoint").and_then(|x| x.as_str()) { e.kuro_slt_endpoint = v.to_owned(); }
                if let Some(v) = s.get("kuro_slt_target").and_then(|x| x.as_str()) { e.kuro_slt_target = v.to_owned(); }
                if let Some(v) = s.get("kuro_slt_replace").and_then(|x| x.as_bool()) { e.kuro_slt_replace = v; }
                if let Some(v) = s.get("kuro_slt_auto").and_then(|x| x.as_bool()) { e.kuro_slt_auto = v; }
                if let Some(v) = s.get("kuro_slt_skip_native").and_then(|x| x.as_bool()) { e.kuro_slt_skip_native = v; }
                if let Some(v) = s.get("kuro_lyrics_fade_sung").and_then(|x| x.as_bool()) { e.kuro_lyrics_fade_sung = v; }
                if let Some(v) = s.get("kuro_romanize_replace").and_then(|x| x.as_bool()) { e.kuro_romanize_replace = v; }
                if let Some(v) = s.get("kuro_lyrics_bg").and_then(|x| x.as_u64()) { e.kuro_lyrics_bg = (v as u8).min(3); }
                if let Some(v) = s.get("kuro_lyrics_scale").and_then(|x| x.as_f64()) { e.kuro_lyrics_scale = (v as f32).clamp(0.5, 1.5); }
                if let Some(v) = s.get("kuro_lyrics_left").and_then(|x| x.as_bool()) { e.kuro_lyrics_left = v; }
                if let Some(v) = s.get("kuro_lyrics_cinema").and_then(|x| x.as_bool()) { e.kuro_lyrics_cinema = v; }
                if let Some(v) = s.get("kuro_lyrics_toolbar").and_then(|x| x.as_bool()) { e.kuro_lyrics_toolbar = v; }
                if let Some(v) = s.get("kuro_now_playing_anim_bg").and_then(|x| x.as_bool()) { e.kuro_now_playing_anim_bg = v; }
                if let Some(v) = s.get("kuro_canvas_full_bleed").and_then(|x| x.as_bool()) { e.kuro_canvas_full_bleed = v; }
                if let Some(v) = s.get("kuro_true_shuffle").and_then(|x| x.as_bool()) { e.kuro_true_shuffle = v; }
                if let Some(v) = s.get("theme_settings").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.theme_settings = v; }
                if let Some(v) = s.get("glasses").and_then(|x| serde_json::from_value(x.clone()).ok()) { e.glasses = v; }
                e.validate_eq();
                self.player.equalizer().configure(e.eq_config());
                self.v.eq.last_eq = None;
                self.save();
            })
            .is_some();
        ctx.toast(
            Some(if ok { Icon::Check } else { Icon::Warning }),
            if ok {
                if ru { "Настройки восстановлены" } else { "Settings restored" }
            } else if ru {
                "Файл kurotify-backup.json не найден или повреждён"
            } else {
                "kurotify-backup.json not found or invalid"
            },
        );
    }

    /// Renders Spicy Lyrics' multi-color moving blurred cover artwork backdrop (using the actual
    /// cover texture's pre-blurred GPU copy with smoothly orbiting counter-drifting UV layers).
    pub fn draw_spicy_cover_bg(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        corner: f32,
        song: &Track,
        intensity: f32,
        animate: bool,
    ) {
        let _ = self
            .art
            .picture(ui.ctx, &self.jobs, &song.art, 240., self.extra.artwork);
        let cover_col = self.cover_color(Some((&song.art, song.color)));
        let blurred = self.art.blurred_in(ui.ctx, &song.art);
        let theme_only = intensity >= 0.99 && self.extra.kuro_lyrics_bg == 3;
        if theme_only {
            let theme = css::active();
            let top = theme
                .panel
                .or(theme.surface_bg)
                .or(theme.bg_top)
                .unwrap_or(Color::hex(0x1b172c))
                .fade(0.92 * intensity);
            let bot = theme
                .bg_bottom
                .or(theme.bg_top)
                .or(theme.panel)
                .unwrap_or(Color::hex(0x0d0b16))
                .fade(0.96 * intensity);
            ui.painter().gradient(area, corner, top, bot, vec2(0.16, 1.0));
            return;
        }
        let solid_only = intensity >= 0.99 && self.extra.kuro_lyrics_bg == 2;

        if let Some(img) = blurred.filter(|_| !solid_only) {
            let moving = animate && !self.extra.reduce;
            if moving {
                let step = if self.extra.eco { 66 } else { 33 };
                ui.ctx.request_repaint_after(Duration::from_millis(step));
            }
            let t = if moving { ui.ctx.time as f32 } else { 0.0 };

            let uv_orbit = |w: f32, cx: f32, cy: f32| {
                let w = w.clamp(0.32, 0.92);
                let x = (cx - w * 0.5).clamp(0.02, 0.98 - w);
                let y = (cy - w * 0.5).clamp(0.02, 0.98 - w);
                rect(x, y, w, w)
            };

            let uv1 = uv_orbit(
                0.58 + 0.06 * (t * 0.13).sin(),
                0.50 + 0.16 * (t * 0.19).sin(),
                0.50 + 0.16 * (t * 0.15).cos(),
            );
            let uv2 = uv_orbit(
                0.44 + 0.06 * (t * 0.17 + 1.1).cos(),
                0.50 + 0.22 * (t * 0.14 + 2.1).cos(),
                0.50 + 0.22 * (t * 0.21 + 0.9).sin(),
            );
            let uv3 = uv_orbit(
                0.50 + 0.05 * (t * 0.11 + 2.4).sin(),
                0.50 - 0.18 * (t * 0.16 + 0.5).sin(),
                0.50 - 0.18 * (t * 0.12 + 1.7).cos(),
            );

            let mut p = ui.painter();
            p.image(area, corner, img, uv1, Color::white(intensity));
            p.image(area, corner, img, uv2, Color::white(0.46 * intensity));
            p.image(area, corner, img, uv3, Color::white(0.28 * intensity));

            // Adaptive contrast veil so white karaoke text pops cleanly even on bright covers.
            let luma = cover_col.luma();
            let top_v = (0.28 + (luma - 0.34).max(0.) * 0.44).clamp(0.26, 0.58) * intensity;
            let bot_v = (0.46 + (luma - 0.34).max(0.) * 0.38).clamp(0.42, 0.72) * intensity;
            p.gradient(
                area,
                corner,
                Color::hex(0x07080e).fade(top_v),
                Color::hex(0x05060b).fade(bot_v),
                vec2(0.12, 1.0),
            );
        } else {
            let top_glow = cover_col.lerp(Color::hex(0x0b0d12), 0.30).fade(0.95 * intensity);
            let bot_glow = cover_col.lerp(Color::hex(0x07080c), 0.65).fade(0.98 * intensity);
            ui.painter().gradient(area, corner, top_glow, bot_glow, vec2(0.16, 1.0));
        }
    }

    /// Full center-panel Spicy Lyrics page (matching the Spicetify Spicy Lyrics experience:
    /// dynamic animated blurred cover backdrop, optional Cinema split-cover layout, floating
    /// glass control pill, and huge karaoke lyrics with sweeping SLT translations).
    pub fn spicy_lyrics_page(&mut self, ui: &mut Ui, insets: (f32, f32)) {
        let ru = i18n::current() == Language::Russian;
        let a = ui.available();
        let Some(song) = self.audio.now_playing.clone() else {
            center(
                ui,
                a,
                if ru { "Ничего не играет" } else { "Nothing playing" },
                20.,
                Weight::Bold,
                MUTED,
            );
            return;
        };

        // Full-height rounded backdrop matching adjacent Liquid Glass panels (flows smoothly under player bar).
        let corner = self.look.radius;
        let bg_rect = Rect {
            min: vec2(a.left(), a.top() + 8.),
            max: vec2(a.right(), a.bottom() - 8.),
        };
        let animate_bg = self.extra.kuro_lyrics_bg == 0;
        self.draw_spicy_cover_bg(ui, bg_rect, corner, &song, 1.0, animate_bg);
        ui.painter().stroke(bg_rect, corner, 1., Color::white(0.08));

        let mut top_y = bg_rect.top() + 12.;

        // Floating frosted glass Spicy Lyrics toolbar pill (toggleable via Interface settings).
        if self.extra.kuro_lyrics_toolbar {
            let bar_w = 316f32.min(bg_rect.width() - 24.);
            let bar_h = 40.;
            let bar = rect(bg_rect.center().x - bar_w * 0.5, top_y, bar_w, bar_h);
            {
                let mut p = ui.painter();
                p.fill(bar, Corner::Capsule, Color::black(0.38));
                p.stroke(bar, Corner::Capsule, 1., Color::white(0.16));
            }
            let step = (bar.width() - 16.) / 7.;
            let slot = |i: usize| {
                Rect::from_center_size(
                    vec2(bar.left() + 8. + (i as f32 + 0.5) * step, bar.center().y),
                    vec2(34., 32.),
                )
            };
            if icon(
                ui,
                "sp-expand",
                slot(0),
                Icon::Expand,
                if ru { "Во весь экран" } else { "Fullscreen" },
                self.v.expanded,
            ) {
                self.show_mode(1);
                self.v.expanded = true;
            }
            if icon(
                ui,
                "sp-cinema",
                slot(1),
                Icon::Disc,
                if ru { "Обложка слева (Cinema View)" } else { "Cinema Split View" },
                self.extra.kuro_lyrics_cinema,
            ) {
                self.extra.kuro_lyrics_cinema ^= true;
                self.save();
            }
            if icon(
                ui,
                "sp-translate",
                slot(2),
                Icon::Sparkles,
                if ru { "Перевод текста (SLT)" } else { "Translate lyrics (SLT)" },
                self.extra.kuro_slt_enabled,
            ) {
                self.extra.kuro_slt_enabled ^= true;
                if self.extra.kuro_slt_enabled {
                    self.v.kuro_slt_manual_uri = Some(song.uri.clone());
                    let target = crate::kurotify_slt::resolve_target_lang(&self.extra.kuro_slt_target, ru).to_ascii_uppercase();
                    ui.ctx.toast(
                        Some(Icon::Sparkles),
                        format!("SLT → {target} ({})", self.extra.kuro_slt_provider.short_name()),
                    );
                }
                self.save();
            }
            if icon(
                ui,
                "sp-mode",
                slot(3),
                Icon::Layers,
                if ru {
                    if self.extra.kuro_slt_replace {
                        "Режим: Заменить оригинал"
                    } else {
                        "Режим: Перевод под строкой"
                    }
                } else if self.extra.kuro_slt_replace {
                    "Mode: Replace original"
                } else {
                    "Mode: Below each line"
                },
                self.extra.kuro_slt_replace,
            ) {
                self.extra.kuro_slt_replace ^= true;
                self.save();
            }
            if icon(
                ui,
                "sp-copy",
                slot(4),
                Icon::Copy,
                if ru { "Копировать текст песни" } else { "Copy lyrics" },
                false,
            ) {
                let key = Route::Lyrics(song.uri.clone());
                if let Some(Page::Lyrics(l)) = self.pages.get(&key).map(Arc::as_ref) {
                    let full = l
                        .lines
                        .iter()
                        .map(|line| line.words.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.ctx.copy_text(full);
                    ui.ctx.toast(
                        Some(Icon::Copy),
                        if ru { "Текст песни скопирован" } else { "Lyrics copied" },
                    );
                }
            }
            if icon(
                ui,
                "sp-settings",
                slot(5),
                Icon::Gear,
                if ru { "Настройки Spicy Lyrics" } else { "Spicy Lyrics Settings" },
                false,
            ) {
                self.open_kuro_modal(ui.ctx, KuroModal::SpicyLyrics);
            }
            if icon(
                ui,
                "sp-close",
                slot(6),
                Icon::Close,
                tr("Close"),
                false,
            ) {
                if !self.v.past.is_empty() {
                    self.history_back();
                } else {
                    self.visit(Route::home());
                }
            }
            top_y = bar.bottom() + 8.;
        }

        let content_rect = Rect {
            min: vec2(bg_rect.left() + 14., top_y),
            max: vec2(bg_rect.right() - 14., (a.bottom() - insets.1 - 6.).max(top_y + 100.)),
        };

        if self.extra.kuro_lyrics_cinema && content_rect.width() >= 700. && content_rect.height() >= 192. {
            let col_w = (content_rect.width() * 0.34).clamp(240., 360.);
            let left_col = rect(content_rect.left() + 12., content_rect.top(), col_w, content_rect.height());
            let caption_w = col_w - 16.;
            let title_str = if song.title.is_empty() { tr("Untitled") } else { &song.title };
            let tl = clamp(ui, title_str, 20., Weight::Bold, caption_w, 2);
            let date = self.kuro_release_date_for(&song);
            let caption_h = 14. + tl.size.y + 4. + 20. + if date.is_some() { 20. } else { 0. };
            // Keep Canvas precedence and its approved 4:5 framing. A theme's shape
            // applies only to a custom picture that will actually be drawn.
            let canvas = self.has_active_canvas();
            let aspect = if canvas { 4. / 5. } else { self.custom_cover_aspect_in_lyrics().unwrap_or(1.) };
            let art_rect = cinema_art(left_col, caption_w, caption_h, aspect);
            self.now_art(ui, art_rect);
            if let Some(node) = ui.access(ui.make_id("cinema-art"), rust_glass::accessibility::Role::Image, art_rect) {
                node.label(if canvas { tr("Canvas video") } else { tr("Artwork") });
            }
            ui.painter().text(
                vec2(left_col.center().x - tl.size.x * 0.5, art_rect.bottom() + 14.),
                &tl,
                WHITE,
            );
            let caption_x = left_col.center().x - caption_w * 0.5;
            let art_y = art_rect.bottom() + 14. + tl.size.y + 4.;
            center(ui, rect(caption_x, art_y, caption_w, 20.), &song.artist_names, 14., Weight::Medium, Color::white(0.76));
            if let Some(date) = date {
                center(ui, rect(caption_x, art_y + 22., caption_w, 18.), &date, 12.5, Weight::Regular, Color::white(0.56));
            }
            let right_rect = Rect {
                min: vec2(left_col.right() + 20., content_rect.top()),
                max: content_rect.max,
            };
            self.verse(ui, right_rect, &song, self.audio.position_ms, true);
        } else {
            self.verse(ui, content_rect, &song, self.audio.position_ms, true);
        }
    }
}
