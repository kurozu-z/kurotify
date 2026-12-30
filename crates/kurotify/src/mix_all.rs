//! Mix for every song: the transport button and what opens when it is pressed.
use super::*;
use rust_glass::widgets::popup::{popup_at, PopupFrom};
use kurotify_core::mix::{AutoMixStyle, KeyCompat, Preset, Transition};
use kurotify_player::EqBlend;

/// Mix settings that apply to every context, not only one playlist.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GlobalMix {
    pub on: bool,
    /// `None` is Auto.
    pub preset: Option<Preset>,
}

impl Desk {
    pub fn mix_menu_id() -> Id {
        Id::new("mix-menu")
    }
    pub fn global_mix(&self) -> bool {
        self.extra.global_mix.on
    }
    /// The transition every pair without one of its own uses, while Mix is on.
    pub(crate) fn global_mix_transition(&self) -> Option<Transition> {
        if !self.extra.global_mix.on {
            return None;
        }
        self.extra.global_mix.preset.map(|preset| match preset {
            Preset::AutoMix => preset.transition(),
            _ => Transition { bars: 4, ..preset.transition() },
        })
    }
    pub fn change_global_mix(&mut self, on: bool, preset: Option<Preset>) {
        if self.extra.global_mix.on == on && self.extra.global_mix.preset == preset {
            return;
        }
        self.extra.global_mix.on = on;
        self.extra.global_mix.preset = preset;
        self.save();
        self.mix_tick()
    }
    /// The popup above the Mix button, like the tempo and key menus.
    pub fn mix_menu(&mut self, ctx: &mut Context) {
        let id = Self::mix_menu_id();
        let anchor = self.v.mix_button;
        let ru = i18n::current() == Language::Russian;
        let before = (self.extra.global_mix.on, self.extra.global_mix.preset);
        let (mut on, mut preset) = before;
        let show_live = on && preset == Some(Preset::AutoMix);
        let live_summary = if show_live {
            let pair = mixer::next_in_global_mix(&self.local)
                .filter(|(a, b)| mixer::mixable(a) && mixer::mixable(b));
            if let Some((a, b)) = pair {
                let ta = self.tempo(&a.uri);
                let tb = self.tempo(&b.uri);
                let analysis = self.preview_automix([a, b]);
                let mut top_parts: Vec<String> = Vec::new();
                if let (Some(ta), Some(tb)) = (ta, tb) {
                    if ta.bpm > 0. && tb.bpm > 0. {
                        top_parts.push(format!("{:.0} → {:.0} BPM", ta.bpm, tb.bpm));
                    }
                    if !ta.key.is_empty() && !tb.key.is_empty() {
                        top_parts.push(format!("{} → {}", ta.key, tb.key));
                    }
                }
                if let Some(an) = analysis {
                    let compat_str = match an.key_compat {
                        KeyCompat::Perfect => Some(if ru { "Идеал" } else { "Perfect" }),
                        KeyCompat::Harmonic => Some(if ru { "Гармония" } else { "Harmonic" }),
                        KeyCompat::EnergyBoost => Some(if ru { "Энергия" } else { "Energy" }),
                        KeyCompat::Clash => Some(if ru { "Защита ключа" } else { "Key-safe" }),
                        KeyCompat::Unknown => None,
                    };
                    if let Some(c) = compat_str {
                        top_parts.push(c.to_string());
                    }
                    let top = if top_parts.is_empty() {
                        if ru { "AutoMix · Следующий переход".to_string() } else { "AutoMix · Next transition".to_string() }
                    } else {
                        top_parts.join(" · ")
                    };
                    let mut bot = match an.style {
                        AutoMixStyle::HarmonicBlend => {
                            let eq = match an.blend.eq {
                                EqBlend::EqSwap => if ru { "3-полосн. EQ" } else { "EQ swap" },
                                _ => if ru { "Своп баса" } else { "Bass swap" },
                            };
                            if ru { format!("{} такт. · {eq}", an.blend.bars) } else { format!("{} bars · {eq}", an.blend.bars) }
                        }
                        AutoMixStyle::BeatSync => {
                            if ru { format!("{} такт. · Битматч", an.blend.bars) } else { format!("{} bars · Beatmatch", an.blend.bars) }
                        }
                        AutoMixStyle::KeySafeSync => {
                            if ru { format!("{} такт. · Фильтр-мост", an.blend.bars) } else { format!("{} bars · Filter bridge", an.blend.bars) }
                        }
                        AutoMixStyle::EchoWash => {
                            let secs = an.blend.length_ms as f32 / 1000.;
                            if ru { format!("Эхо + Реверб · {secs:.1}с") } else { format!("Echo + Reverb · {secs:.1}s") }
                        }
                        AutoMixStyle::ReverbDissolve => {
                            let secs = an.blend.length_ms as f32 / 1000.;
                            if ru { format!("Реверб-переход · {secs:.1}с") } else { format!("Reverb dissolve · {secs:.1}s") }
                        }
                    };
                    let trimmed = an.trimmed_outro_ms + an.trimmed_intro_ms;
                    if trimmed >= 1_200 {
                        let ts = trimmed as f32 / 1000.;
                        bot.push_str(&if ru { format!(" · −{ts:.1}с пауз") } else { format!(" · −{ts:.1}s silence") });
                    }
                    Some((top, bot))
                } else {
                    Some((
                        if ru { "AutoMix активен".into() } else { "AutoMix active".into() },
                        if ru { "Анализ следующей пары треков…".into() } else { "Analyzing upcoming tracks…".into() },
                    ))
                }
            } else {
                Some((
                    if ru { "Kurotify AutoMix".into() } else { "Kurotify AutoMix".into() },
                    if ru { "Подбирает сведение под BPM, ключ и волну".into() } else { "Adapts to BPM, Camelot key & energy".into() },
                ))
            }
        } else {
            None
        };

        const WIDTH: f32 = transpose::SongMenu::WIDTH;
        let height = if live_summary.is_some() { 454. } else { 398. };
        let at = vec2(anchor.center().x - WIDTH * 0.5, anchor.top() - height - 8.);
        let from = PopupFrom::Fill { rect: anchor, corner: Corner::Capsule };
        popup_at(ctx, id, from, Some(at), WIDTH, |ui| {
            let line = |ui: &mut Ui, h: f32| row(ui, h).shrink2(vec2(8., 0.));
            let a = line(ui, 48.);
            text(ui, sub(a, 0., 4., a.width() - 52., 24.), tr("Mix"), 17., Weight::Bold, WHITE);
            text_snug(ui, sub(a, 0., 26., a.width(), 18.), tr("All songs go over into each other"), 12.5, Weight::Regular, MUTED);
            let a = line(ui, 38.);
            text_snug(ui, sub(a, 0., 0., a.width() - 60., 38.), tr("Mix all songs"), 14., Weight::Medium, WHITE);
            let r = ui.in_rect("mix-all", sub(a, a.width() - 52., 5., 52., 28.), |ui| {
                ui.add(Toggle::new(&mut on).scale(0.86).tint(accent_color()))
            });
            ui.ctx.access_label(r.id, tr("Mix all songs"));

            if let Some((top, bot)) = &live_summary {
                let card = line(ui, 46.);
                let box_r = card.shrink2(vec2(0., 2.));
                ui.painter().fill(box_r, 10., Color::white(0.06));
                ui.painter().stroke(box_r, 10., 1., accent_color().fade(0.28));
                text_snug(ui, sub(box_r, 10., 5., box_r.width() - 20., 16.), top, 11.5, Weight::Semibold, WHITE);
                text_snug(ui, sub(box_r, 10., 22., box_r.width() - 20., 15.), bot, 11., Weight::Regular, MUTED);
                ui.space(4.);
            }

            let a = line(ui, 26.);
            text(ui, sub(a, 0., 2., a.width(), 18.), tr("Transition"), 12., Weight::Semibold, MUTED);

            // Hero flagship AutoMix button
            let hero_row = line(ui, 34.);
            let active_am = preset == Some(Preset::AutoMix);
            let (r, h) = hit(ui, "mix-preset-automix", hero_row, "AutoMix");
            let hb = PressEffect::update(ui.ctx, &r, 1.).rect;
            let bg = if active_am {
                accent_color().lerp(WHITE, 0.82)
            } else {
                Color::white(0.10 + 0.08 * h)
            };
            let fg = if active_am { Color::BLACK } else { WHITE };
            ui.painter().fill(hb, Corner::Capsule, bg);
            if !active_am {
                ui.painter().stroke(hb, Corner::Capsule, 1., accent_color().fade(0.32 + 0.28 * h));
            }
            ui.painter().icon(vec2(hb.left() + 18., hb.center().y), 14., Icon::Sparkles, if active_am { Color::BLACK } else { accent_color() });
            text_snug(ui, sub(hb, 30., 0., hb.width() - 96., hb.height()), "AutoMix", 13., Weight::Bold, fg);
            let tag = if ru { "Умный" } else { "Smart" };
            let tag_l = ui.layout_text(tag, &TextStyle::new(11.).weight(Weight::Semibold));
            ui.painter().text(
                vec2(hb.right() - tag_l.size.x - 14., (hb.center().y - tag_l.size.y * 0.5).round()),
                &tag_l,
                if active_am { Color::black(0.62) } else { MUTED },
            );
            if r.clicked() {
                preset = Some(Preset::AutoMix);
            }
            ui.space(8.);

            let choices: Vec<Option<Preset>> = std::iter::once(None)
                .chain(Preset::ALL.into_iter().filter(|&p| p != Preset::AutoMix).map(Some))
                .collect();
            const COLS: usize = 2;
            const H: f32 = 30.;
            const GAP: f32 = 6.;
            let rows = choices.len().div_ceil(COLS);
            let grid = line(ui, rows as f32 * H + (rows - 1) as f32 * GAP);
            let w = (grid.width() - GAP) / COLS as f32;
            for (n, option) in choices.into_iter().enumerate() {
                let (col, row) = (n % COLS, n / COLS);
                let b = rect(grid.left() + col as f32 * (w + GAP), grid.top() + row as f32 * (H + GAP), w, H);
                let label = option.map_or("Auto", Preset::label);
                if chip(ui, ("mix-preset", n), b, tr(label), 12.5, preset == option) {
                    preset = option
                }
            }
        });
        if (on, preset) != before {
            self.change_global_mix(on, preset)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_for_all_songs_keeps_its_switch_and_transition() {
        let off = GlobalMix::default();
        assert!(!off.on && off.preset.is_none());
        let saved: GlobalMix = serde_json::from_str(r#"{"on":true,"preset":"wave"}"#).unwrap();
        assert!(saved.on);
        assert_eq!(saved.preset, Some(Preset::Wave));
        let am: GlobalMix = serde_json::from_str(r#"{"on":true,"preset":"auto_mix"}"#).unwrap();
        assert!(am.on && am.preset == Some(Preset::AutoMix));
        assert_eq!(serde_json::from_str::<GlobalMix>("{}").unwrap(), off);
    }
}
