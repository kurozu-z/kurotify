//! Native collection actions; no new service, authorization or audio calls.
use super::kuro_tools as tools;
use crate::*;
use std::{
    collections::{VecDeque, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    sync::Arc,
};

#[derive(Default)]
pub(crate) struct CollectionState {
    context: Option<(String, u64)>,
    shuffled: Option<Arc<[usize]>>,
    report: Option<Vec<String>>,
    report_page: usize,
    last: VecDeque<String>,
}

fn label<'a>(en: &'a str, ru: &'a str) -> &'a str {
    if crate::i18n::current() == crate::i18n::Language::Russian {
        ru
    } else {
        en
    }
}
fn remember(last: &mut VecDeque<String>, id: &str) {
    if id.is_empty() || last.back().is_some_and(|s| s == id) {
        return;
    }
    last.retain(|old| old != id);
    last.push_back(id.to_owned());
    if last.len() > 16 {
        last.pop_front();
    }
}
fn artist_key(t: &Track) -> &str {
    t.artists
        .first()
        .map(|a| {
            if a.uri.is_empty() {
                a.name.as_str()
            } else {
                a.uri.as_str()
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or(t.artist_names.as_str())
}
fn signature(tracks: &[Track], base: Option<&[usize]>) -> u64 {
    let mut hash = DefaultHasher::new();
    let mut record = |i: usize, t: &Track| {
        i.hash(&mut hash);
        t.uri.hash(&mut hash);
        t.playable.hash(&mut hash);
        t.title.hash(&mut hash);
        artist_key(t).hash(&mut hash);
        t.duration_ms.hash(&mut hash);
    };
    match base {
        Some(order) => {
            for &i in order {
                if let Some(t) = tracks.get(i) {
                    record(i, t)
                }
            }
        }
        None => {
            for (i, t) in tracks.iter().enumerate() {
                record(i, t)
            }
        }
    }
    hash.finish()
}
impl Desk {
    /// Returns the formatted release date for `song`, triggering an automatic background fetch if needed.
    pub(crate) fn kuro_release_date_for(&mut self, song: &Track) -> Option<String> {
        if !self.extra.kuro_release_date {
            return None;
        }
        let ru = i18n::current() == Language::Russian;
        let al = song.album.as_ref()?;
        if al.uri.starts_with("spotify:album:") {
            match self.v.kuro_release_dates.get(&al.uri) {
                Some(Some((iso, prec))) => {
                    if let Some(d) = crate::kurotify_slt::format_release_date(iso, prec.as_deref(), ru) {
                        return Some(d);
                    }
                }
                Some(None) => {}
                None => {
                    if self.v.kuro_release_dates.len() >= 256 {
                        self.v.kuro_release_dates.clear();
                    }
                    self.v.kuro_release_dates.insert(al.uri.clone(), None);
                    self.jobs.kuro_release_date(al.uri.clone());
                }
            }
        }
        let p = self.pages.get(&Route::item(&al.uri))?;
        let Page::Album(album) = p.as_ref() else {
            return None;
        };
        tools::release_date(&album.year).map(str::to_owned)
    }

    pub(crate) fn kuro_release_caption(&mut self, song: &Track) -> Option<String> {
        self.kuro_release_date_for(song)
    }

    pub(crate) fn kuro_collection_tools(
        &mut self,
        ui: &mut Ui,
        name: &str,
        uri: &str,
        tracks: &[Track],
        base: Option<&[usize]>,
    ) -> Option<Arc<[usize]>> {
        if !self.extra.kuro_true_shuffle || tracks.is_empty() || self.v.rendering_old {
            return None;
        }
        let now_id = self
            .audio
            .now_playing
            .as_ref()
            .map(|t| t.uri.as_str())
            .unwrap_or("");
        remember(&mut self.v.kuro_library.last, now_id);

        let state = &mut self.v.kuro_library;
        if state.context.as_ref().is_some_and(|(u, _)| u != uri) {
            state.context = None;
            state.shuffled = None;
            state.report = None;
            state.report_page = 0;
        }
        let mut sig = None;
        if state.shuffled.is_some() || state.report.is_some() {
            let next = signature(tracks, base);
            sig = Some(next);
            if state.context.as_ref().is_none_or(|(_, h)| *h != next) {
                state.context = None;
                state.shuffled = None;
                state.report = None;
                state.report_page = 0;
            }
        }
        let is_shuffled = state.shuffled.is_some();
        let report_open = state.report.is_some();
        let width = ui.available_width();
        let narrow = width < 375.;
        let height = if narrow { 70. } else { 36. };
        let bar = ui.allocate(vec2(width, height));
        let grid = |i: usize| {
            let per = if narrow { 2 } else { 3 };
            let w = ((width - 6. * (per - 1) as f32) / per as f32).clamp(1., 168.);
            sub(
                bar,
                (i % per) as f32 * (w + 6.),
                (i / per) as f32 * 34.,
                w,
                30.,
            )
        };
        let shuffle = pill(
            ui,
            ("kuro-shuffle", uri),
            grid(0),
            label("True Shuffle", "Перемешать"),
            None,
            is_shuffled,
        );
        let random = pill(
            ui,
            ("kuro-random", uri),
            grid(1),
            label("Random song", "Случайный трек"),
            None,
            false,
        );
        let dup = pill(
            ui,
            ("kuro-duplicates", uri),
            grid(2),
            label("Find duplicates", "Найти дубли"),
            None,
            report_open,
        );
        if shuffle || random || dup {
            let indices: Vec<usize> = base.map_or_else(
                || (0..tracks.len()).collect(),
                |o| o.iter().copied().filter(|&i| i < tracks.len()).collect(),
            );
            let rows: Vec<_> = indices
                .iter()
                .map(|&i| {
                    let t = &tracks[i];
                    tools::Row {
                        id: &t.uri,
                        title: &t.title,
                        artist: artist_key(t),
                        duration_ms: t.duration_ms,
                        eligible: t.playable && !self.track_blocked(t),
                    }
                })
                .collect();
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64;
            self.v.kuro_library.context = Some((
                uri.to_owned(),
                sig.unwrap_or_else(|| signature(tracks, base)),
            ));
            let recent: Vec<_> = self
                .v
                .kuro_library
                .last
                .iter()
                .map(String::as_str)
                .collect();
            if shuffle {
                self.v.kuro_library.report = None;
                self.v.kuro_library.shuffled = if is_shuffled {
                    None
                } else {
                    Some(
                        tools::true_shuffle(&rows, 2, &recent, seed)
                            .into_iter()
                            .map(|i| indices[i])
                            .collect::<Vec<_>>()
                            .into(),
                    )
                };
            } else if random {
                if let Some(pos) = tools::random_pick(&rows, &recent, seed) {
                    let t = &tracks[indices[pos]];
                    remember(&mut self.v.kuro_library.last, &t.uri);
                    // Hand the click to the same host action as a regular track row;
                    // it owns queueing, access checks and all output.
                    if !(self.current(&t.uri) && self.audio.is_playing()) {
                        let displayed: Vec<_> =
                            indices.iter().map(|&i| tracks[i].clone()).collect();
                        self.play_index(name, uri, &displayed, pos, ui.ctx.time);
                    }
                } else {
                    ui.ctx.toast(
                        Some(Icon::Music),
                        label("No available tracks", "Нет доступных треков"),
                    );
                }
            } else if report_open {
                self.v.kuro_library.report = None;
            } else {
                self.v.kuro_library.shuffled = None; // report row numbers now match the visible base order.
                let result = tools::duplicates(&rows)
                    .into_iter()
                    .map(|group| {
                        let kind = match group.kind {
                            tools::Match::SameId => label("Same track", "Один и тот же трек"),
                            tools::Match::SimilarMetadata => {
                                label("Similar recording", "Возможно, разные издания")
                            }
                        };
                        let first = &tracks[indices[group.rows[0]]];
                        let numbers = group
                            .rows
                            .iter()
                            .map(|i| (i + 1).to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!(
                            "{} · {} / {} · #{}",
                            kind, first.title, first.artist_names, numbers
                        )
                    })
                    .collect();
                self.v.kuro_library.report = Some(result);
                self.v.kuro_library.report_page = 0;
            }
        }
        if let Some(lines) = &self.v.kuro_library.report {
            if lines.is_empty() {
                para(
                    ui,
                    label(
                        "No duplicates in these rows.",
                        "В показанных строках дублей нет.",
                    ),
                );
            } else {
                let pages = lines.len().div_ceil(6);
                let page = &mut self.v.kuro_library.report_page;
                *page = (*page).min(pages - 1);
                for line in lines.iter().skip(*page * 6).take(6) {
                    para(ui, line);
                }
                if pages > 1 {
                    let bar = ui.allocate(vec2(ui.available_width(), 32.));
                    if *page > 0
                        && icon(
                            ui,
                            ("kuro-dup-prev", uri),
                            sub(bar, 0., 0., 30., 30.),
                            Icon::ChevronLeft,
                            label("Previous page", "Назад"),
                            false,
                        )
                    {
                        *page -= 1;
                    }
                    if *page + 1 < pages
                        && icon(
                            ui,
                            ("kuro-dup-next", uri),
                            sub(bar, 116., 0., 30., 30.),
                            Icon::ChevronRight,
                            label("Next page", "Далее"),
                            false,
                        )
                    {
                        *page += 1;
                    }
                    text(
                        ui,
                        sub(bar, 36., 0., 75., 30.),
                        &format!("{} / {}", *page + 1, pages),
                        12.,
                        Weight::Regular,
                        MUTED,
                    );
                }
            }
            ui.space(6.);
        }
        self.v.kuro_library.shuffled.clone()
    }
}
