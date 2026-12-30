//! Mix: tempo, key and beats of songs as Spotify knows them, and how one song goes over into the
//! next in time with both.

use crate::proto::{first_bytes, first_varint, parse_fields};
use crate::{SpClient, SpotifyError};
use kurotify_audio::{Blend, Curve, EqBlend, FilterBlend, VolumeBlend};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Kinds of `extended-metadata`.
const BEATS: u64 = 217;
const AUDIO_ATTRIBUTES: u64 = 222;
const WAVEFORM: u64 = 237;
/// Tracks per request for tempos.
pub const TEMPO_BATCH: usize = 100;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tempo {
    pub bpm: f32,
    /// Place on the Camelot wheel, like "8A". Empty when it is not known.
    pub key: String,
    /// Color of that key as 0xRRGGBB.
    pub color: Option<u32>,
}

/// The value of every entity in a batched response, by URI.
pub(crate) fn entries(raw: &[u8]) -> Result<Vec<(String, &[u8])>, SpotifyError> {
    let mut out = Vec::new();
    for array in parse_fields(raw)?.into_iter().filter(|f| f.num == 2 && f.wire == 2) {
        for data in parse_fields(array.bytes)?.into_iter().filter(|f| f.num == 3 && f.wire == 2) {
            let data = parse_fields(data.bytes)?;
            let (Some(uri), Some(any)) = (first_bytes(&data, 2), first_bytes(&data, 3)) else { continue };
            if let Some(value) = first_bytes(&parse_fields(any)?, 2) {
                out.push((String::from_utf8_lossy(uri).into_owned(), value))
            }
        }
    }
    Ok(out)
}

fn parse_tempo(value: &[u8]) -> Option<Tempo> {
    let fields = parse_fields(value).ok()?;
    let bpm = fields.iter().find(|f| f.num == 1 && f.wire == 1).and_then(|f| f.bytes.try_into().ok()).map(f64::from_le_bytes)?;
    if !bpm.is_finite() || bpm <= 0. {
        return None;
    }
    let camelot = first_bytes(&fields, 2).and_then(|key| parse_fields(key).ok()).and_then(|key| first_bytes(&key, 3)).and_then(|c| parse_fields(c).ok()).unwrap_or_default();
    let string = |n| first_bytes(&camelot, n).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or_default();
    Some(Tempo {
        bpm: bpm as f32,
        key: string(1).to_owned(),
        color: string(2).strip_prefix('#').filter(|c| c.len() == 6).and_then(|c| u32::from_str_radix(c, 16).ok()),
    })
}

/// Where the beats of a song are, and what it sounds like between them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// Time of every beat in ms, and whether a bar begins with it.
    pub beats: Vec<(u32, bool)>,
    /// Display amplitudes of lows, mids and highs, evenly spread over the song.
    pub wave: Vec<[u8; 3]>,
}

fn parse_beats(value: &[u8]) -> Option<Vec<(u32, bool)>> {
    let fields = parse_fields(value).ok()?;
    let per_bar = first_varint(&fields, 1).filter(|n| (2..=12).contains(n)).unwrap_or(4) as usize;
    let mut beats: Vec<(u32, bool)> = fields
        .iter()
        .filter(|f| f.num == 2 && f.wire == 2)
        .filter_map(|f| {
            let beat = parse_fields(f.bytes).ok()?;
            // Protobuf leaves zeros out, so a song that begins on a beat has no time there.
            let at = beat.iter().find(|f| f.num == 1 && f.wire == 5).map_or(Some(0.), |f| f.bytes.try_into().ok().map(f32::from_le_bytes))?;
            (at.is_finite() && at >= 0.).then(|| ((at * 1000.) as u32, first_varint(&beat, 3) == Some(1)))
        })
        .collect();
    beats.sort_by_key(|b| b.0);
    if !beats.iter().any(|b| b.1) {
        beats.iter_mut().step_by(per_bar).for_each(|b| b.1 = true)
    }
    (beats.len() > 8).then_some(beats)
}

fn parse_wave(value: &[u8]) -> Option<Vec<[u8; 3]>> {
    let fields = parse_fields(value).ok()?;
    let band = |n: u32| {
        let mut rest = first_bytes(&fields, n).unwrap_or_default();
        let mut out: Vec<u64> = Vec::with_capacity(rest.len());
        while let Some(end) = rest.iter().position(|b| b & 0x80 == 0) {
            out.push(rest[..=end].iter().take(9).enumerate().fold(0, |v, (i, b)| v | ((b & 0x7f) as u64) << (7 * i)));
            rest = &rest[end + 1..];
        }
        out
    };
    let bands = [3, 4, 5].map(band);
    let peaks = bands.each_ref().map(|b| b.iter().copied().max().unwrap_or(0));
    if peaks == [0; 3] {
        return None;
    }
    let len = bands.iter().map(Vec::len).max()?;
    // The editor normalizes each frequency band separately, before interpolating
    // samples. Do this once per grid, including when a whole band is silent.
    let level = |i: usize, band: usize| {
        let value = bands[band].get(i).copied().unwrap_or(0) as f64;
        let ratio = value / peaks[band].max(1) as f64;
        (255. * ratio.powf([0.55, 0.8, 1.8][band])).round() as u8
    };
    Some((0..len).map(|i| [0, 1, 2].map(|band| level(i, band))).collect())
}

/// Ready-made transitions Spotify offers under these names, plus Kurotify's adaptive AutoMix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    AutoMix,
    Fade,
    Rise,
    Blend,
    Wave,
    Melt,
    Slam,
    Dissolve,
    Surge,
    Afterglow,
    NoTransition,
}
impl Preset {
    pub const ALL: [Self; 11] = [
        Self::AutoMix, Self::Fade, Self::Rise, Self::Blend, Self::Wave, Self::Melt,
        Self::Slam, Self::Dissolve, Self::Surge, Self::Afterglow, Self::NoTransition,
    ];
    /// The name shown for this transition.
    pub fn label(self) -> &'static str {
        match self {
            Self::AutoMix => "AutoMix",
            Self::Fade => "Fade",
            Self::Rise => "Rise",
            Self::Blend => "Blend",
            Self::Wave => "Wave",
            Self::Melt => "Melt",
            Self::Slam => "Slam",
            Self::Dissolve => "Dissolve",
            Self::Surge => "Surge",
            Self::Afterglow => "Afterglow",
            Self::NoTransition => "No transition",
        }
    }
    /// The settings this preset starts from.
    pub fn transition(self) -> Transition {
        let mut t = Transition { preset: Some(self), ..Default::default() };
        match self {
            Self::AutoMix => { t.volume = VolumeBlend::Overlap; t.eq = EqBlend::BassSwap; }
            Self::Fade => { t.eq = EqBlend::None; }
            Self::Rise => { t.volume = VolumeBlend::Overlap; }
            Self::Blend => { t.volume = VolumeBlend::Overlap; t.eq = EqBlend::EqSwap; }
            Self::Wave => { t.volume = VolumeBlend::Overlap; t.filter = FilterBlend::LowPassIn; }
            Self::Melt => { t.volume = VolumeBlend::Overlap; t.filter = FilterBlend::HighPassIn; }
            Self::Slam => { t.volume = VolumeBlend::Cut; t.eq = EqBlend::None; }
            Self::Dissolve => { t.volume = VolumeBlend::FadeInFadeOut; t.eq = EqBlend::None; }
            Self::Surge => { t.volume = VolumeBlend::Overlap; t.filter = FilterBlend::HighPass; }
            Self::Afterglow => { t.eq = EqBlend::EqSwap; }
            Self::NoTransition => { t.volume = VolumeBlend::Cut; t.eq = EqBlend::None; }
        }
        t
    }
}
/// The new-effects palette Spotify unlocks after "Try out".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FxStyle {
    #[default]
    None,
    ReverbOutCentre,
    ReverbCutEnd,
    ReverbOutEnd,
    EchoHalfCutEnd,
    EchoHalfOutEnd,
    Echo3QCutEnd,
    Echo3QOutEnd,
    Echo1CutEnd,
    Echo1OutEnd,
    DelayHalfCutEnd,
    Delay3QCutEnd,
}
impl FxStyle {
    pub const ALL: [Self; 12] = [
        Self::None, Self::ReverbOutCentre, Self::ReverbCutEnd, Self::ReverbOutEnd,
        Self::EchoHalfCutEnd, Self::EchoHalfOutEnd, Self::Echo3QCutEnd, Self::Echo3QOutEnd,
        Self::Echo1CutEnd, Self::Echo1OutEnd, Self::DelayHalfCutEnd, Self::Delay3QCutEnd,
    ];
    /// The options shown in the Spotify control menu, in order.
    pub const MENU: [Self; 12] = [
        Self::ReverbOutCentre, Self::ReverbCutEnd, Self::ReverbOutEnd, Self::DelayHalfCutEnd,
        Self::Delay3QCutEnd, Self::EchoHalfCutEnd, Self::EchoHalfOutEnd, Self::Echo3QCutEnd,
        Self::Echo3QOutEnd, Self::Echo1CutEnd, Self::Echo1OutEnd, Self::None,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::ReverbOutCentre => "Reverb out center",
            Self::ReverbCutEnd => "Reverb cut end",
            Self::ReverbOutEnd => "Reverb out end",
            Self::EchoHalfCutEnd => "Echo ½ cut end",
            Self::EchoHalfOutEnd => "Echo ½ out end",
            Self::Echo3QCutEnd => "Echo ¾ cut end",
            Self::Echo3QOutEnd => "Echo ¾ out end",
            Self::Echo1CutEnd => "Echo 1 cut end",
            Self::Echo1OutEnd => "Echo 1 out end",
            Self::DelayHalfCutEnd => "Delay ½ cut end",
            Self::Delay3QCutEnd => "Delay ¾ cut end",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopStyle {
    #[default]
    None,
    OneBeat,
    TwoBeat,
    FourBeat,
    EightBeat,
    SixteenBeat,
    HalvingEnd,
}
impl LoopStyle {
    pub fn beats(self) -> u8 {
        match self {
            Self::None => 0,
            Self::OneBeat => 1,
            Self::TwoBeat => 2,
            Self::FourBeat | Self::HalvingEnd => 4,
            Self::EightBeat => 8,
            Self::SixteenBeat => 16,
        }
    }

    pub const ALL: [Self; 7] = [
        Self::None, Self::OneBeat, Self::TwoBeat, Self::FourBeat,
        Self::EightBeat, Self::SixteenBeat, Self::HalvingEnd,
    ];
    /// The options shown in the Spotify control menu, in order.
    pub const MENU: [Self; 7] = [
        Self::OneBeat, Self::TwoBeat, Self::FourBeat, Self::EightBeat,
        Self::SixteenBeat, Self::HalvingEnd, Self::None,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::OneBeat => "1 beat loop",
            Self::TwoBeat => "2 beat loop",
            Self::FourBeat => "4 beat loop",
            Self::EightBeat => "8 beat loop",
            Self::SixteenBeat => "16 beat loop",
            Self::HalvingEnd => "Loop halving",
        }
    }
}
/// Whether the incoming song is speed-matched to the outgoing one's beat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Beatmatch {
    /// Match when both songs have a usable beat grid.
    #[default]
    Auto,
    On,
    Off,
}
/// What the listener chose for a pair of songs. Without a choice [`plan`] decides.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transition {
    pub bars: u8,
    pub volume: VolumeBlend,
    pub eq: EqBlend,
    pub filter: FilterBlend,
    /// Beats that the way out of the first song and the way into the second are moved by.
    pub shift: [i16; 2],
    /// Explicit source positions for free dragging and millisecond nudges. Older
    /// saved transitions use the beat-relative shifts above.
    pub start_ms: [Option<u64>; 2],
    /// Hand-shaped curves for the outgoing and incoming lane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_out_curve: Option<Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_in_curve: Option<Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eq_out_curve: Option<Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eq_in_curve: Option<Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_out_curve: Option<Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_in_curve: Option<Curve>,
    /// The named preset this came from, or `None` for a hand-tuned transition.
    #[serde(default)]
    pub preset: Option<Preset>,
    /// Extra effect, available after opting into the new effects.
    #[serde(default)]
    pub effect: FxStyle,
    /// Loop pointed at the end of the overlap, available after opting in.
    #[serde(default)]
    pub looping: LoopStyle,
    /// Whether the incoming song is sped up to match the outgoing one's beat.
    #[serde(default)]
    pub beatmatch: Beatmatch,
}
impl Default for Transition {
    fn default() -> Self {
        Self {
            bars: 8,
            volume: VolumeBlend::Smooth,
            eq: EqBlend::BassSwap,
            filter: FilterBlend::None,
            shift: [0; 2],
            start_ms: [None; 2],
            volume_out_curve: None,
            volume_in_curve: None,
            eq_out_curve: None,
            eq_in_curve: None,
            filter_out_curve: None,
            filter_in_curve: None,
            preset: None,
            effect: FxStyle::None,
            looping: LoopStyle::None,
            beatmatch: Beatmatch::Auto,
        }
    }
}
/// Ready-made transitions, starting with Kurotify AutoMix.
pub const PRESETS: [Preset; 11] = Preset::ALL;

/// What [`plan`] knows about a song. Tempo is 0, key is empty, and there is no grid when Spotify has none.
#[derive(Clone, Copy)]
pub struct Song<'a> {
    pub duration_ms: u64,
    pub bpm: f32,
    /// Camelot wheel key such as `"8A"` or `"12B"`. Empty when unknown.
    pub key: &'a str,
    pub grid: Option<&'a Grid>,
}
impl Song<'_> {
    fn beat_ms(&self) -> f32 {
        if self.bpm > 0. { 60_000. / self.bpm } else { 500. }
    }
    fn beats(&self) -> &[(u32, bool)] {
        self.grid.map_or(&[], |g| &g.beats)
    }
    fn wave(&self) -> &[[u8; 3]] {
        self.grid.map_or(&[], |g| &g.wave)
    }
    fn bars_ms(&self, count: u8) -> u64 {
        let mut bars = self.beats().iter().enumerate().filter(|(_, b)| b.1).map(|(i, _)| i);
        let per_bar = bars.next().zip(bars.next()).map_or(4, |(from, to)| to - from);
        (f32::from(count) * per_bar as f32 * self.beat_ms()) as u64
    }
    /// The last bar from which `length` still fits before the music ends, moved by `shift` beats.
    fn leaves(&self, length: u64, shift: i16) -> u64 {
        let beats = self.beats();
        let end = beats.last().map_or(self.duration_ms, |b| (b.0 as u64 + self.beat_ms() as u64).min(self.duration_ms));
        let latest = end.saturating_sub(length);
        let at = match beats.iter().rposition(|b| b.1 && b.0 as u64 <= latest) {
            Some(n) => beats[n.saturating_add_signed(shift as isize).min(beats.len() - 1)].0 as u64,
            None => latest.saturating_add_signed((shift as f32 * self.beat_ms()) as i64),
        };
        at.min(self.duration_ms.saturating_sub(length))
    }
    /// The first bar, moved by `shift` beats.
    fn enters(&self, shift: i16) -> u64 {
        let beats = self.beats();
        match beats.iter().position(|b| b.1) {
            Some(n) => beats[n.saturating_add_signed(shift as isize).min(beats.len() - 1)].0 as u64,
            None => (shift.max(0) as f32 * self.beat_ms()) as u64,
        }
    }
}
/// How fast the second song has to play for its beats to fall on those of the first. Twice or half
/// the tempo falls on them too. `None` when they are too far apart to hide it.
fn matched(a: f32, b: f32) -> Option<f32> {
    let ratio = if a > 0. && b > 0. { a / b } else { return None };
    [1., 2., 0.5].into_iter().map(|k| ratio * k).find(|r| (0.92..=1.08).contains(r))
}
/// Whether the two songs have beat grids and a tempo ratio that can be matched.
pub fn beatmatchable(a: &Song, b: &Song) -> Option<f32> {
    matched(a.bpm, b.bpm).filter(|_| !a.beats().is_empty() && !b.beats().is_empty())
}

fn limit_ms(a: &Song, b: &Song) -> u64 {
    (a.duration_ms.min(b.duration_ms) / 5).min(35_000)
}

/// Whole bars that can be used without truncating the overlap.
pub fn bar_options(a: &Song, b: &Song) -> impl Iterator<Item = u8> {
    let limit = limit_ms(a, b);
    let durations = [2, 4, 8, 16].map(|n| (n, a.bars_ms(n)));
    durations.into_iter().filter_map(move |(n, length)| (250..=limit).contains(&length).then_some(n))
}
/// Harmonic compatibility of two tracks on the Camelot wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCompat {
    /// Identical key (e.g. `8A -> 8A`).
    Perfect,
    /// Adjacent wheel step or relative major/minor (e.g. `8A -> 9A`, `12A -> 1A`, `8A -> 8B`).
    Harmonic,
    /// Energy lift (`±2` same mode) or smooth diagonal modal shift.
    EnergyBoost,
    /// Harmonically clashing keys.
    Clash,
    /// One or both keys are unknown.
    Unknown,
}

/// High-level transition strategy chosen by Kurotify AutoMix for a pair of tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoMixStyle {
    /// Long phrase-locked beatmatched DJ blend (compatible BPM + harmonic key).
    HarmonicBlend,
    /// Crisp beatmatched bass-swap blend (compatible BPM, neutral/energy key).
    BeatSync,
    /// Tight beatmatched high-pass/reverb bridge to avoid melodic key clash.
    KeySafeSync,
    /// Free-time tempo-synced echo + filter handoff for rhythmic tracks with different BPMs.
    EchoWash,
    /// Free-time atmospheric reverb dissolve for melodic/ballad/non-gridded transitions.
    ReverbDissolve,
}

/// Detailed AutoMix decision returned by [`analyze_automix`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoMixAnalysis {
    pub blend: Blend,
    pub key_compat: KeyCompat,
    pub style: AutoMixStyle,
    pub beatmatched: bool,
    /// Trailing silence trimmed from the outgoing track, in ms.
    pub trimmed_outro_ms: u64,
    /// Leading silence trimmed from the incoming track, in ms.
    pub trimmed_intro_ms: u64,
}

fn parse_camelot(raw: &str) -> Option<(u8, bool)> {
    let s = raw.trim();
    if s.len() < 2 || !s.is_ascii() {
        return None;
    }
    let (num_str, mode_str) = s.split_at(s.len() - 1);
    let minor = match mode_str.as_bytes()[0] {
        b'A' | b'a' => true,
        b'B' | b'b' => false,
        _ => return None,
    };
    let num: u8 = num_str.parse().ok()?;
    (1..=12).contains(&num).then_some((num, minor))
}

/// Compares two Camelot wheel keys (e.g. `"8A"` and `"9A"`).
pub fn camelot_compat(a: &str, b: &str) -> KeyCompat {
    match (parse_camelot(a), parse_camelot(b)) {
        (Some((na, ma)), Some((nb, mb))) => {
            let diff = (na as i8 - nb as i8).rem_euclid(12) as u8;
            let dist = diff.min(12 - diff);
            match (dist, ma == mb) {
                (0, true) => KeyCompat::Perfect,
                (0, false) | (1, true) => KeyCompat::Harmonic,
                (2, true) | (1, false) => KeyCompat::EnergyBoost,
                _ => KeyCompat::Clash,
            }
        }
        _ => KeyCompat::Unknown,
    }
}

fn bin_energy([low, mid, high]: [u8; 3]) -> f32 {
    (0.42 * low as f32 + 0.43 * mid as f32 + 0.15 * high as f32) / 255.
}

fn ms_to_bin(ms: u64, duration_ms: u64, len: usize) -> usize {
    if len <= 1 || duration_ms == 0 {
        return 0;
    }
    ((ms as f64 / duration_ms as f64) * len as f64).floor().clamp(0., (len - 1) as f64) as usize
}

fn bin_to_ms(bin: usize, duration_ms: u64, len: usize) -> u64 {
    if len == 0 {
        return 0;
    }
    ((bin as f64 / len as f64) * duration_ms as f64).round().clamp(0., duration_ms as f64) as u64
}

fn wave_window(wave: &[[u8; 3]], duration_ms: u64, start_ms: u64, end_ms: u64) -> ([f32; 3], f32) {
    if wave.is_empty() || duration_ms == 0 || end_ms <= start_ms {
        return ([0.5; 3], 0.5);
    }
    let b0 = ms_to_bin(start_ms, duration_ms, wave.len());
    let b1 = ms_to_bin(end_ms, duration_ms, wave.len()).max(b0);
    let slice = &wave[b0..=b1];
    let n = slice.len().max(1) as f32;
    let (mut l, mut m, mut h, mut e) = (0., 0., 0., 0.);
    for &sample in slice {
        l += sample[0] as f32 / 255.;
        m += sample[1] as f32 / 255.;
        h += sample[2] as f32 / 255.;
        e += bin_energy(sample);
    }
    ([l / n, m / n, h / n], e / n)
}

fn body_reference(song: &Song) -> Option<([f32; 3], f32)> {
    if song.wave().len() < 8 || song.duration_ms < 5_000 {
        return None;
    }
    let start = song.duration_ms / 5;
    let end = (song.duration_ms * 3 / 4).max(start + 1);
    Some(wave_window(song.wave(), song.duration_ms, start, end))
}

fn find_active_end_ms(a: &Song, body_e: Option<f32>) -> u64 {
    let wave = a.wave();
    if wave.len() < 8 || a.duration_ms < 5_000 {
        return a.beats().last().map_or(a.duration_ms, |b| (b.0 as u64 + a.beat_ms() as u64).min(a.duration_ms));
    }
    let body_e = body_e.unwrap_or(0.5);
    let floor_ms = (a.duration_ms * 72 / 100).max(a.duration_ms.saturating_sub(32_000));
    let floor_bin = ms_to_bin(floor_ms, a.duration_ms, wave.len());
    let thresh = (body_e * 0.15).max(0.045);
    for i in (floor_bin..wave.len()).rev() {
        let lo = i.saturating_sub(1);
        let hi = (i + 1).min(wave.len() - 1);
        let avg = wave[lo..=hi].iter().copied().map(bin_energy).sum::<f32>() / (hi - lo + 1) as f32;
        if avg >= thresh {
            return (bin_to_ms(i + 1, a.duration_ms, wave.len()) + 300).min(a.duration_ms);
        }
    }
    floor_ms
}

fn find_outro_drop_ms(a: &Song, active_end_ms: u64, body: ([f32; 3], f32)) -> Option<u64> {
    let wave = a.wave();
    if wave.len() < 16 || active_end_ms < 20_000 {
        return None;
    }
    let (body_bands, body_e) = body;
    let search_start = (a.duration_ms * 70 / 100).max(active_end_ms.saturating_sub(36_000));
    let mut t = active_end_ms;
    while t > search_start + 1_500 {
        let (bands, e) = wave_window(wave, a.duration_ms, t.saturating_sub(1_500), t);
        if e >= body_e * 0.72 || bands[1] >= body_bands[1] * 0.78 {
            return (active_end_ms.saturating_sub(t) >= 3_000).then_some(t);
        }
        t = t.saturating_sub(1_000);
    }
    // Whole outro region was already quieter than the main chorus.
    (active_end_ms.saturating_sub(search_start) >= 3_000).then_some(search_start)
}

fn find_first_sound_ms(b: &Song, body_e: Option<f32>) -> u64 {
    let wave = b.wave();
    if wave.len() < 8 || b.duration_ms < 5_000 {
        return 0;
    }
    let body_e = body_e.unwrap_or(0.5);
    let ceil_ms = (b.duration_ms * 15 / 100).min(18_000);
    let ceil_bin = ms_to_bin(ceil_ms, b.duration_ms, wave.len());
    let thresh = (body_e * 0.11).max(0.038);
    for i in 0..=ceil_bin {
        let hi = (i + 1).min(wave.len() - 1);
        let avg = wave[i..=hi].iter().copied().map(bin_energy).sum::<f32>() / (hi - i + 1) as f32;
        if avg >= thresh {
            let ms = bin_to_ms(i, b.duration_ms, wave.len());
            return if ms <= 350 { 0 } else { ms };
        }
    }
    ceil_ms
}

fn snap_bar_leave(a: &Song, target_ms: u64, min_ms: u64, max_ms: u64) -> u64 {
    let clamped = target_ms.clamp(min_ms, max_ms);
    let beats = a.beats();
    if beats.is_empty() {
        return clamped;
    }
    // Prefer the closest bar start inside [min_ms..=max_ms], falling back to the latest bar <= max_ms.
    beats
        .iter()
        .filter(|b| b.1)
        .map(|b| b.0 as u64)
        .filter(|&ms| ms >= min_ms && ms <= max_ms)
        .min_by_key(|&ms| ms.abs_diff(clamped))
        .or_else(|| beats.iter().rev().find(|b| b.1 && b.0 as u64 <= max_ms).map(|b| b.0 as u64))
        .unwrap_or(clamped)
}

fn snap_bar_enter(b: &Song, first_sound_ms: u64, max_ms: u64, beatmatched: bool) -> u64 {
    let cap = max_ms.min((b.duration_ms / 6).min(20_000));
    let beats = b.beats();
    if beats.is_empty() {
        return first_sound_ms.min(cap);
    }
    let tol = (b.beat_ms() as u64).max(450);
    if beatmatched {
        // Lock cleanly to the first bar at or near where audible audio starts.
        beats
            .iter()
            .filter(|b| b.1)
            .map(|b| b.0 as u64)
            .find(|&ms| ms <= cap && ms + tol >= first_sound_ms)
            .or_else(|| beats.iter().find(|b| b.1 && b.0 as u64 <= cap).map(|b| b.0 as u64))
            .unwrap_or_else(|| first_sound_ms.min(cap))
    } else if first_sound_ms == 0 {
        0
    } else {
        // For free-time atmospheric transitions, keep the exact musical entry unless a bar is right next to it.
        beats
            .iter()
            .filter(|b| b.1)
            .map(|b| b.0 as u64)
            .find(|&ms| ms <= cap && ms.abs_diff(first_sound_ms) <= 500)
            .unwrap_or_else(|| first_sound_ms.min(cap))
    }
}

/// Kurotify's adaptive AutoMix engine: analyzes BPM, Camelot harmonic key, beat grid,
/// and 3-band energy waveforms of both songs to craft a tailored DJ transition.
pub fn analyze_automix(a: &Song, b: &Song) -> Option<AutoMixAnalysis> {
    let limit = limit_ms(a, b);
    if limit < 250 {
        return None;
    }

    let key_compat = camelot_compat(a.key, b.key);
    let sync_speed = beatmatchable(a, b);
    let body_a = body_reference(a);
    let body_b = body_reference(b);

    let active_end_a = find_active_end_ms(a, body_a.map(|(_, e)| e));
    let trimmed_outro_ms = a.duration_ms.saturating_sub(active_end_a);
    let outro_drop_a = body_a.and_then(|ref_a| find_outro_drop_ms(a, active_end_a, ref_a));
    let outro_span_a = outro_drop_a.map(|drop| active_end_a.saturating_sub(drop));

    let first_sound_b = find_first_sound_ms(b, body_b.map(|(_, e)| e));
    let trimmed_intro_ms = first_sound_b;

    // Inspect opening character of song B right after first audible sound.
    let (intro_bands_b, intro_e_b) = wave_window(
        b.wave(),
        b.duration_ms,
        first_sound_b,
        (first_sound_b + 6_000).min(b.duration_ms),
    );
    let (first2_bands_b, first2_e_b) = wave_window(
        b.wave(),
        b.duration_ms,
        first_sound_b,
        (first_sound_b + 2_000).min(b.duration_ms),
    );
    let (body_bands_b, body_e_b) = body_b.unwrap_or(([0.5; 3], 0.5));
    let intro_lows_rel = intro_bands_b[0] / body_bands_b[0].max(0.15);
    let intro_soft = body_b.is_some() && intro_e_b < body_e_b * 0.56;
    let intro_punchy = body_b.is_some()
        && ((first2_e_b > body_e_b * 0.62 && first2_bands_b[0] > body_bands_b[0] * 0.58)
            || intro_lows_rel > 0.78);

    // Inspect outgoing character of song A near active_end_a.
    let tail_probe = 8_000u64.min(active_end_a / 4).max(1_000);
    let tail_start = active_end_a.saturating_sub(tail_probe);
    let tail_mid = tail_start + tail_probe / 2;
    let (outro_bands_a, outro_e_a) = wave_window(a.wave(), a.duration_ms, tail_start, active_end_a);
    let (_, tail_first_e) = wave_window(a.wave(), a.duration_ms, tail_start, tail_mid);
    let (_, tail_second_e) = wave_window(a.wave(), a.duration_ms, tail_mid, active_end_a);
    let (body_bands_a, body_e_a) = body_a.unwrap_or(([0.5; 3], 0.5));
    let outro_lows_rel = outro_bands_a[0] / body_bands_a[0].max(0.15);
    let outro_mids_rel = outro_bands_a[1] / body_bands_a[1].max(0.15);
    let outro_fading = body_a.is_some()
        && (outro_drop_a.is_some() || tail_second_e < tail_first_e * 0.76 || outro_e_a < body_e_a * 0.62);
    let outro_hard = body_a.is_some() && outro_drop_a.is_none() && tail_second_e >= body_e_a * 0.68;

    let mut blend = Blend { speed: 1., ..Default::default() };
    let style;
    let beatmatched;

    if let Some(speed) = sync_speed {
        let avail_bars: Vec<u8> = bar_options(a, b).collect();
        if !avail_bars.is_empty() {
            beatmatched = true;
            let pick_bars = |desired: u8| -> u8 {
                avail_bars.iter().copied().filter(|&n| n <= desired).last().unwrap_or(avail_bars[0])
            };

            let desired_bars: u8 = match key_compat {
                KeyCompat::Perfect | KeyCompat::Harmonic => {
                    let b16 = a.bars_ms(16);
                    let b8 = a.bars_ms(8);
                    let b4 = a.bars_ms(4);
                    if outro_hard && intro_punchy {
                        4
                    } else if let Some(span) = outro_span_a {
                        // Fit the mix inside the actual outro phrase so we don't trample the final chorus.
                        if b16 <= 22_000 && span >= b16 * 75 / 100 && (outro_fading || intro_soft) {
                            16
                        } else if b8 <= 20_000 && (span + 3_500 >= b8 || intro_soft) {
                            8
                        } else if b4 >= 5_000 {
                            4
                        } else {
                            8
                        }
                    } else if b16 <= 22_000 && (outro_fading || intro_soft) && !outro_hard {
                        16
                    } else if b8 <= 20_000 {
                        8
                    } else {
                        4
                    }
                }
                KeyCompat::EnergyBoost | KeyCompat::Unknown => {
                    let b8 = a.bars_ms(8);
                    if outro_hard && intro_punchy {
                        4
                    } else if let Some(span) = outro_span_a {
                        if b8 <= 18_000 && span + 2_500 >= b8 { 8 } else { 4 }
                    } else if !outro_hard && !intro_punchy && b8 <= 17_000 {
                        8
                    } else {
                        4
                    }
                }
                KeyCompat::Clash => {
                    // Tight beatmatched bridge so clashing melodies never linger together.
                    if a.bars_ms(4) <= 10_500 { 4 } else { 2 }
                }
            };

            let bars = pick_bars(desired_bars);
            let length_ms = a.bars_ms(bars).min(limit);
            blend.bars = bars;
            blend.length_ms = length_ms;
            blend.speed = speed;

            match key_compat {
                KeyCompat::Perfect | KeyCompat::Harmonic => {
                    style = AutoMixStyle::HarmonicBlend;
                    if outro_lows_rel > 0.55 && intro_lows_rel > 0.55 {
                        blend.volume = VolumeBlend::Overlap;
                        blend.eq = EqBlend::BassSwap;
                        blend.filter = if outro_mids_rel > 0.68 { FilterBlend::HighPassHalf } else { FilterBlend::None };
                    } else if intro_soft {
                        blend.volume = VolumeBlend::Overlap;
                        blend.eq = EqBlend::EqSwap;
                        blend.filter = if key_compat == KeyCompat::Perfect { FilterBlend::LowPassIn } else { FilterBlend::None };
                    } else if intro_punchy && outro_fading {
                        blend.volume = VolumeBlend::Smooth;
                        blend.eq = EqBlend::BassSwapAtStart;
                        blend.filter = FilterBlend::HighPassHalf;
                    } else {
                        blend.volume = VolumeBlend::Overlap;
                        blend.eq = EqBlend::BassSwap;
                        blend.filter = FilterBlend::None;
                    }
                    if outro_hard {
                        blend.reverb_amount = 0.20;
                    }
                }
                KeyCompat::EnergyBoost | KeyCompat::Unknown => {
                    style = AutoMixStyle::BeatSync;
                    if intro_soft {
                        blend.volume = VolumeBlend::Smooth;
                        blend.eq = EqBlend::BassSwap;
                        blend.filter = FilterBlend::LowPassIn;
                    } else if outro_lows_rel > 0.50 && intro_lows_rel > 0.50 {
                        blend.volume = VolumeBlend::Smooth;
                        blend.eq = EqBlend::BassSwap;
                        blend.filter = FilterBlend::HighPassHalf;
                    } else {
                        blend.volume = VolumeBlend::Smooth;
                        blend.eq = EqBlend::BassSwap;
                        blend.filter = FilterBlend::None;
                    }
                }
                KeyCompat::Clash => {
                    style = AutoMixStyle::KeySafeSync;
                    blend.volume = VolumeBlend::FadeInFadeOut;
                    blend.eq = EqBlend::BassCuts;
                    blend.filter = FilterBlend::HighPass;
                    blend.reverb_amount = 0.22;
                    blend.reverb_centre = true;
                }
            }
        } else {
            beatmatched = false;
            style = AutoMixStyle::ReverbDissolve;
        }
    } else {
        beatmatched = false;
        style = AutoMixStyle::ReverbDissolve;
    }

    let style = if !beatmatched {
        // Incompatible BPM or missing beat grid: never trainwreck two rhythms for 16s!
        let big_jump = a.bpm > 0. && b.bpm > 0. && {
            let r = a.bpm / b.bpm;
            r > 1.35 || r < 0.74
        };
        let desired_ms: u64 = if big_jump && intro_punchy {
            3_600
        } else if outro_hard || intro_punchy {
            4_200
        } else if outro_fading && intro_soft {
            6_800
        } else if outro_fading || intro_soft {
            5_600
        } else {
            4_800
        };
        let length_ms = desired_ms.min(limit).max(250);
        blend.bars = 0;
        blend.speed = 1.;
        blend.length_ms = length_ms;

        if a.bpm > 0. && (outro_lows_rel > 0.38 || outro_hard || (big_jump && intro_punchy)) {
            // Pro DJ tempo-switch: beat-synced echo wash + bass fade-out + gentle high-pass lift.
            let raw_echo = (a.beat_ms() * 0.5).round() as u32;
            let echo_ms = if raw_echo < 180 {
                (a.beat_ms().round() as u32).clamp(180, 550)
            } else {
                raw_echo.clamp(180, 550)
            };
            blend.volume = if intro_punchy {
                VolumeBlend::FadeInFastOut
            } else {
                VolumeBlend::FadeInFadeOut
            };
            blend.eq = EqBlend::BassFadeOut;
            blend.filter = if big_jump && intro_punchy {
                FilterBlend::HighPass
            } else {
                FilterBlend::HighPassHalf
            };
            blend.echo_ms = echo_ms;
            blend.echo_amount = 0.30;
            blend.echo_feedback = 0.34;
            blend.echo_cut = false;
            blend.reverb_amount = 0.20;
            blend.reverb_cut = false;
            blend.reverb_centre = false;
            AutoMixStyle::EchoWash
        } else {
            // Lush velvet reverb dissolve for melodic/acoustic/soft tracks.
            blend.volume = if intro_soft && outro_fading {
                VolumeBlend::Smooth
            } else {
                VolumeBlend::FadeInFadeOut
            };
            blend.eq = if outro_lows_rel > 0.45 && intro_lows_rel > 0.45 {
                EqBlend::BassFadeOut
            } else {
                EqBlend::None
            };
            blend.filter = if key_compat == KeyCompat::Clash {
                FilterBlend::LowPass
            } else {
                FilterBlend::None
            };
            blend.reverb_amount = 0.30;
            blend.reverb_cut = false;
            blend.reverb_centre = true;
            AutoMixStyle::ReverbDissolve
        }
    } else {
        style
    };

    if blend.length_ms < 250 {
        return None;
    }

    // Place leave_ms on the musical outro phrase (never cutting before 68% of the song).
    let max_leave = active_end_a
        .saturating_sub(blend.length_ms)
        .min(a.duration_ms.saturating_sub(blend.length_ms));
    let min_leave = (a.duration_ms * 68 / 100).min(max_leave);
    let ideal_leave = match outro_drop_a {
        Some(drop) if drop <= max_leave && max_leave.saturating_sub(drop) <= 10_000 => drop,
        _ => max_leave,
    };
    blend.leave_ms = snap_bar_leave(a, ideal_leave, min_leave, max_leave)
        .min(a.duration_ms.saturating_sub(blend.length_ms));

    // Place enter_ms right where incoming music begins (locked to a bar when beatmatched).
    let heard = (blend.length_ms as f64 * blend.speed as f64).ceil() as u64;
    let max_enter = b.duration_ms.saturating_sub(heard);
    blend.enter_ms = snap_bar_enter(b, first_sound_b, max_enter, beatmatched).min(max_enter);

    Some(AutoMixAnalysis {
        blend,
        key_compat,
        style,
        beatmatched,
        trimmed_outro_ms,
        trimmed_intro_ms,
    })
}

/// Plans an adaptive AutoMix transition for two tracks.
pub fn plan_automix(a: &Song, b: &Song) -> Option<Blend> {
    analyze_automix(a, b).map(|analysis| analysis.blend)
}

/// Two analyzed songs can swap bass even when their tempos are too far apart to sync.
fn auto(grids: bool) -> Transition {
    Transition {
        bars: if grids { 8 } else { 4 },
        eq: if grids { EqBlend::BassSwap } else { EqBlend::None },
        ..Default::default()
    }
}
/// Where and how `a` goes over into `b`. `None` when one of them is too short for it.
pub fn plan(a: &Song, b: &Song, chosen: Option<&Transition>) -> Option<Blend> {
    if chosen.is_some_and(|t| t.preset == Some(Preset::NoTransition)) {
        return None;
    }
    if chosen.is_some_and(|t| t.preset == Some(Preset::AutoMix)) {
        return plan_automix(a, b);
    }
    // The same tempo is no use without knowing where the beats are.
    let possible = beatmatchable(a, b);
    let beaten = chosen.map_or(true, |t| !matches!(t.beatmatch, Beatmatch::Off));
    let speed = possible.filter(|_| beaten);
    let t = chosen.copied().unwrap_or_else(|| auto(!a.beats().is_empty() && !b.beats().is_empty()));
    let bars = if speed.is_some() {
        bar_options(a, b).filter(|&n| n <= t.bars).last().unwrap_or(0)
    } else {
        0
    };
    // Keep the chosen bars for re-enabling beatmatching, independently of the free fade.
    let count = if bars > 0 { bars } else if !beaten { 4 } else { t.bars };
    let length_ms = a.bars_ms(count).min(limit_ms(a, b));
    let beat_ms = a.beat_ms();
    let (echo_ms, echo_cut) = match t.effect {
        FxStyle::EchoHalfCutEnd | FxStyle::DelayHalfCutEnd => ((beat_ms * 0.5) as u32, true),
        FxStyle::EchoHalfOutEnd => ((beat_ms * 0.5) as u32, false),
        FxStyle::Echo3QCutEnd | FxStyle::Delay3QCutEnd => ((beat_ms * 0.75) as u32, true),
        FxStyle::Echo3QOutEnd => ((beat_ms * 0.75) as u32, false),
        FxStyle::Echo1CutEnd => (beat_ms as u32, true),
        FxStyle::Echo1OutEnd => (beat_ms as u32, false),
        _ => (0, false),
    };
    let (reverb_amount, reverb_cut, reverb_centre) = match t.effect {
        FxStyle::ReverbOutCentre => (0.34, false, true),
        FxStyle::ReverbCutEnd => (0.34, true, false),
        FxStyle::ReverbOutEnd => (0.34, false, false),
        _ => (0., false, false),
    };
    let echo_amount = if echo_ms > 0 { 0.42 } else { 0. };
    let echo_feedback = if matches!(t.effect, FxStyle::DelayHalfCutEnd | FxStyle::Delay3QCutEnd) || echo_ms == 0 { 0. } else { 0.38 };
    let speed = speed.filter(|_| bars > 0).unwrap_or(1.);
    let heard = (length_ms as f64 * speed as f64).ceil() as u64;
    (length_ms >= 250).then(|| Blend {
        leave_ms: t.start_ms[0].unwrap_or_else(|| a.leaves(length_ms, t.shift[0])).min(a.duration_ms - length_ms),
        enter_ms: t.start_ms[1].unwrap_or_else(|| b.enters(t.shift[1])).min(b.duration_ms.saturating_sub(heard)),
        length_ms,
        bars,
        speed,
        volume: t.volume,
        eq: t.eq,
        filter: t.filter,
        loop_ms: (beat_ms * f32::from(t.looping.beats())).round() as u32,
        halve_loop: t.looping == LoopStyle::HalvingEnd,
        volume_out: t.volume_out_curve.unwrap_or_default(),
        volume_in: t.volume_in_curve.unwrap_or_default(),
        eq_out: t.eq_out_curve.unwrap_or_default(),
        eq_in: t.eq_in_curve.unwrap_or_default(),
        filter_out: t.filter_out_curve.unwrap_or_default(),
        filter_in: t.filter_in_curve.unwrap_or_default(),
        echo_ms,
        echo_amount,
        echo_feedback,
        echo_cut,
        reverb_amount,
        reverb_cut,
        reverb_centre,
    })
}

impl SpClient {
    /// Beats and waveform of one track. Either may be missing.
    pub async fn grid(&self, uri: &str) -> Result<Grid, SpotifyError> {
        let (uris, mut grid) = ([uri], Grid::default());
        let (beats, wave) = tokio::join!(self.extended_metadata(&uris, BEATS), self.extended_metadata(&uris, WAVEFORM));
        if let Some((_, value)) = entries(&beats?)?.first() {
            grid.beats = parse_beats(value).unwrap_or_default()
        }
        if let Some((_, value)) = wave.as_deref().ok().and_then(|raw| entries(raw).ok()).unwrap_or_default().first() {
            grid.wave = parse_wave(value).unwrap_or_default()
        }
        Ok(grid)
    }
    /// Tempo and key of up to [`TEMPO_BATCH`] tracks by URI. Those Spotify has not analyzed are left out.
    pub async fn tempos(&self, uris: &[String]) -> Result<HashMap<String, Tempo>, SpotifyError> {
        let raw = self.extended_metadata(uris, AUDIO_ATTRIBUTES).await?;
        Ok(entries(&raw)?.into_iter().filter_map(|(uri, value)| Some((uri, parse_tempo(value)?))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{field_bytes, field_string, field_varint};

    fn attributes(bpm: f64, camelot: Option<(&str, &str)>) -> Vec<u8> {
        let mut out = vec![1 << 3 | 1];
        out.extend(bpm.to_le_bytes());
        if let Some((value, color)) = camelot {
            let (mut wheel, mut key) = (Vec::new(), Vec::new());
            field_string(&mut wheel, 1, value);
            field_string(&mut wheel, 2, color);
            field_string(&mut key, 1, "D#");
            field_varint(&mut key, 2, 1);
            field_bytes(&mut key, 3, &wheel);
            field_bytes(&mut out, 2, &key);
        }
        out
    }

    /// A song with a bar of four beats, beginning at `from`.
    fn grid(bpm: f32, from: u32, beats: usize) -> Grid {
        Grid { beats: (0..beats).map(|n| (from + (n as f32 * 60_000. / bpm) as u32, n % 4 == 0)).collect(), wave: Vec::new() }
    }
    fn song(bpm: f32, grid: Option<&Grid>) -> Song<'_> {
        Song { duration_ms: 180_000, bpm, key: "", grid }
    }

    fn blend_kind(b: &Blend) -> (f32, EqBlend) {
        (b.speed, b.eq)
    }

    #[test]
    fn beats_and_waveforms_are_read_from_the_wire() {
        let mut raw = Vec::new();
        field_varint(&mut raw, 1, 3);
        for n in 0..12u32 {
            let mut beat = Vec::new();
            if n > 0 {
                beat.push(1 << 3 | 5);
                beat.extend((n as f32 * 0.5).to_le_bytes());
            }
            field_varint(&mut beat, 3, (n % 3 + 1) as u64);
            field_bytes(&mut raw, 2, &beat);
        }
        let beats = parse_beats(&raw).unwrap();
        assert_eq!((beats[0], beats[1], beats[3]), ((0, true), (500, false), (1500, true)));
        let mut raw = Vec::new();
        field_bytes(&mut raw, 3, &[0, 200, 1, 50]);
        field_bytes(&mut raw, 4, &[20, 40, 0]);
        field_bytes(&mut raw, 5, &[50, 100]);
        assert_eq!(parse_wave(&raw).unwrap(), [[0, 146, 73], [255, 255, 255], [119, 0, 0]]);
        let mut silent = Vec::new();
        field_bytes(&mut silent, 3, &[0, 0, 0]);
        assert!(parse_wave(&silent).is_none());
        assert!(parse_wave(&[]).is_none() && parse_beats(&[]).is_none());
    }

    #[test]
    fn songs_meet_on_the_first_beat_of_a_bar() {
        let (a, b) = (grid(120., 250, 340), grid(124., 700, 300));
        let blend = plan(&song(120., Some(&a)), &song(124., Some(&b)), None).unwrap();
        assert_eq!((blend.length_ms, blend.enter_ms), (16_000, 700));
        assert!(a.beats.contains(&(blend.leave_ms as u32, true)), "{} is no first beat", blend.leave_ms);
        let end = a.beats.last().unwrap().0 as u64 + 500;
        assert!(blend.leave_ms + blend.length_ms <= end && blend.leave_ms + blend.length_ms + 2_000 > end, "as late as it fits");
        assert!((blend.speed - 120. / 124.).abs() < 1e-3);
        let moved = Transition { shift: [-4, 8], ..Default::default() };
        let moved = plan(&song(120., Some(&a)), &song(124., Some(&b)), Some(&moved)).unwrap();
        assert_eq!((blend.leave_ms - moved.leave_ms, moved.enter_ms), (2_000, b.beats[8].0 as u64));
    }

    #[test]
    fn free_time_keeps_the_chosen_bars_and_exact_positions() {
        let (a, b) = (grid(120., 0, 360), grid(122., 0, 366));
        let (a, b) = (song(120., Some(&a)), song(122., Some(&b)));
        let mut t = Transition { bars: 8, start_ms: [Some(140_010), Some(90)], ..Default::default() };
        let sync = plan(&a, &b, Some(&t)).unwrap();
        assert_eq!((sync.bars, sync.length_ms, sync.leave_ms, sync.enter_ms), (8, 16_000, 140_010, 90));
        t.beatmatch = Beatmatch::Off;
        let free = plan(&a, &b, Some(&t)).unwrap();
        assert_eq!((free.speed, free.bars, free.length_ms), (1., 0, 8000));
        t.beatmatch = Beatmatch::On;
        assert_eq!(plan(&a, &b, Some(&t)), Some(sync));
        assert_eq!(bar_options(&a, &Song { duration_ms: 60_000, ..b }).collect::<Vec<_>>(), [2, 4]);
        let legacy: Transition = serde_json::from_str(r#"{"shift":[-1,2]}"#).unwrap();
        assert_eq!(legacy.start_ms, [None; 2]);
        assert_eq!(plan(&a, &b, Some(&legacy)).unwrap().enter_ms, 983);
        let far = plan(&a, &Song { bpm: 150., ..b }, None).unwrap();
        assert_eq!((far.speed, far.eq, far.bars, far.length_ms), (1., EqBlend::BassSwap, 0, 16_000));
    }

    #[test]
    fn looping_and_delay_follow_the_outgoing_tempo() {
        let a = song(120., None);
        let mut t = Transition { looping: LoopStyle::TwoBeat, effect: FxStyle::Delay3QCutEnd, ..Default::default() };
        let delay = plan(&a, &a, Some(&t)).unwrap();
        assert_eq!((delay.loop_ms, delay.echo_ms, delay.echo_feedback), (1000, 375, 0.));
        t.looping = LoopStyle::HalvingEnd;
        t.effect = FxStyle::EchoHalfOutEnd;
        let echo = plan(&a, &a, Some(&t)).unwrap();
        assert!(echo.halve_loop && echo.echo_feedback > 0. && !echo.echo_cut);
        assert_eq!(echo.echo_ms, 250);
        assert_eq!(plan(&a, &a, Some(&Preset::NoTransition.transition())), None);
    }

    #[test]
    fn tempo_is_matched_only_where_it_can_be_hidden() {
        assert!((matched(139., 135.).unwrap() - 1.0296).abs() < 1e-3);
        assert!((matched(140., 70.).unwrap() - 1.).abs() < 1e-3, "every other beat falls on one");
        assert_eq!(matched(90., 128.), None);
        assert_eq!(matched(0., 128.), None);
        let blind = plan(&song(120., None), &song(122., None), None).unwrap();
        assert_eq!((blend_kind(&blind), blind.length_ms), ((1., EqBlend::None), 8_000), "without beats it is a short fade");
        let far = plan(&song(90., None), &song(128., None), None).unwrap();
        assert_eq!((far.speed, far.eq, far.enter_ms), (1., EqBlend::None, 0));
        assert_eq!(far.leave_ms + far.length_ms, 180_000);
    }

    #[test]
    fn short_songs_and_wild_shifts_stay_inside_the_song() {
        let short = Song { duration_ms: 600, bpm: 120., key: "", grid: None };
        assert_eq!(plan(&short, &song(120., None), None), None);
        let g = grid(120., 0, 340);
        for shift in [[-30_000, -30_000], [30_000, 30_000]] {
            for grid in [None, Some(&g)] {
                let t = Transition { shift, bars: 16, ..Default::default() };
                let blend = plan(&song(120., grid), &song(120., grid), Some(&t)).unwrap();
                assert!(blend.leave_ms + blend.length_ms <= 180_000, "{shift:?}: {blend:?}");
            }
        }
    }

    #[test]
    fn tempo_and_key_are_read_per_track() {
        let mut array = Vec::new();
        field_varint(&mut array, 2, AUDIO_ATTRIBUTES);
        for (uri, value) in [("spotify:track:a", attributes(138.7, Some(("2A", "#5CEFA2")))), ("spotify:track:b", attributes(90., None)), ("spotify:track:c", attributes(0., None))] {
            let (mut any, mut data) = (Vec::new(), Vec::new());
            field_string(&mut any, 1, "type.googleapis.com/x");
            field_bytes(&mut any, 2, &value);
            field_string(&mut data, 2, uri);
            field_bytes(&mut data, 3, &any);
            field_bytes(&mut array, 3, &data);
        }
        let mut raw = Vec::new();
        field_bytes(&mut raw, 2, &array);
        let all: HashMap<_, _> = entries(&raw).unwrap().into_iter().filter_map(|(u, v)| Some((u, parse_tempo(v)?))).collect();
        assert_eq!(all["spotify:track:a"], Tempo { bpm: 138.7, key: "2A".into(), color: Some(0x5cefa2) });
        assert_eq!(all["spotify:track:b"], Tempo { bpm: 90., ..Default::default() });
        assert!(!all.contains_key("spotify:track:c"), "0 BPM means that it is not known");
    }

    #[test]
    fn camelot_wheel_compatibility_recognizes_harmonic_matches_and_clashes() {
        assert_eq!(camelot_compat("8A", "8A"), KeyCompat::Perfect);
        assert_eq!(camelot_compat("8A", "9A"), KeyCompat::Harmonic);
        assert_eq!(camelot_compat("12A", "1A"), KeyCompat::Harmonic);
        assert_eq!(camelot_compat("8A", "8B"), KeyCompat::Harmonic);
        assert_eq!(camelot_compat("8A", "10A"), KeyCompat::EnergyBoost);
        assert_eq!(camelot_compat("8A", "7B"), KeyCompat::EnergyBoost);
        assert_eq!(camelot_compat("8A", "2B"), KeyCompat::Clash);
        assert_eq!(camelot_compat("8A", "3A"), KeyCompat::Clash);
        assert_eq!(camelot_compat("", "8A"), KeyCompat::Unknown);
        assert_eq!(camelot_compat("99Z", "8A"), KeyCompat::Unknown);
    }

    #[test]
    fn automix_trims_dead_silence_and_locks_to_outro_phrase() {
        // 180s track at 120 BPM (bar = 2s, 180 bins = 1 bin/sec):
        // Song A: loud body 0..154s, soft outro 154..170s, dead silence 170..180s.
        let mut g_a = grid(120., 0, 360);
        g_a.wave = (0..180).map(|s| {
            if s < 154 { [210, 200, 170] }
            else if s < 170 { [120, 100, 90] }
            else { [4, 4, 2] }
        }).collect();
        // Song B: 4s of dead silence at start, then soft intro 4..16s, loud body 16..180s.
        let mut g_b = grid(122., 0, 366);
        g_b.wave = (0..180).map(|s| {
            if s < 4 { [2, 2, 2] }
            else if s < 16 { [60, 100, 90] }
            else { [210, 200, 170] }
        }).collect();

        let a = Song { duration_ms: 180_000, bpm: 120., key: "8A", grid: Some(&g_a) };
        let b = Song { duration_ms: 180_000, bpm: 122., key: "9A", grid: Some(&g_b) };
        let res = analyze_automix(&a, &b).unwrap();

        assert_eq!(res.key_compat, KeyCompat::Harmonic);
        assert_eq!(res.style, AutoMixStyle::HarmonicBlend);
        assert!(res.beatmatched);
        assert_eq!(res.blend.bars, 8);
        assert_eq!(res.blend.eq, EqBlend::EqSwap);
        assert_eq!(res.blend.volume, VolumeBlend::Overlap);
        assert!(res.trimmed_outro_ms >= 8_000, "trimmed silent tail: {}", res.trimmed_outro_ms);
        assert!(res.blend.leave_ms + res.blend.length_ms <= 171_500, "finishes before dead tail: {:?}", res.blend);
        assert!(res.blend.enter_ms >= 3_500 && res.blend.enter_ms <= 6_500, "skips silent intro onto bar: {}", res.blend.enter_ms);
        assert!(g_a.beats.contains(&(res.blend.leave_ms as u32, true)));
        assert!(g_b.beats.contains(&(res.blend.enter_ms as u32, true)));
    }

    #[test]
    fn automix_handles_key_clash_tightly_and_incompatible_bpm_with_fx_wash() {
        let mut g_a = grid(124., 0, 372);
        g_a.wave = vec![[200, 190, 160]; 180];
        let mut g_b = grid(126., 0, 378);
        g_b.wave = vec![[200, 190, 160]; 180];

        // Clashing keys at compatible BPM -> short tight KeySafeSync with high-pass & bass cut.
        let a = Song { duration_ms: 180_000, bpm: 124., key: "8A", grid: Some(&g_a) };
        let b_clash = Song { duration_ms: 180_000, bpm: 126., key: "2B", grid: Some(&g_b) };
        let clash = analyze_automix(&a, &b_clash).unwrap();
        assert_eq!(clash.style, AutoMixStyle::KeySafeSync);
        assert!(clash.beatmatched);
        assert_eq!(clash.blend.bars, 4);
        assert_eq!(clash.blend.filter, FilterBlend::HighPass);
        assert!(clash.blend.reverb_amount > 0.);

        // Incompatible BPM (92 -> 136 BPM, rhythmic) -> tight EchoWash, never a 16s trainwreck!
        let mut g_slow = grid(92., 0, 276);
        g_slow.wave = vec![[190, 180, 140]; 180];
        let mut g_fast = grid(136., 0, 408);
        g_fast.wave = vec![[210, 190, 170]; 180];
        let slow = Song { duration_ms: 180_000, bpm: 92., key: "5A", grid: Some(&g_slow) };
        let fast = Song { duration_ms: 180_000, bpm: 136., key: "5A", grid: Some(&g_fast) };
        let wash = analyze_automix(&slow, &fast).unwrap();
        assert_eq!(wash.style, AutoMixStyle::EchoWash);
        assert!(!wash.beatmatched);
        assert_eq!(wash.blend.speed, 1.);
        assert_eq!(wash.blend.bars, 0);
        assert!(wash.blend.length_ms <= 5_500, "tight wash instead of trainwreck: {}", wash.blend.length_ms);
        assert!(wash.blend.echo_ms >= 180 && wash.blend.echo_amount > 0.);
        assert!(wash.blend.reverb_amount > 0.);

        // Soft ballad without BPM -> ReverbDissolve.
        let ballad_a = Song { duration_ms: 180_000, bpm: 0., key: "", grid: None };
        let ballad_b = Song { duration_ms: 180_000, bpm: 0., key: "", grid: None };
        let rev = analyze_automix(&ballad_a, &ballad_b).unwrap();
        assert_eq!(rev.style, AutoMixStyle::ReverbDissolve);
        assert!(rev.blend.reverb_amount > 0. && rev.blend.reverb_centre);

        // Selecting Preset::AutoMix via plan() routes directly into plan_automix().
        let via_plan = plan(&slow, &fast, Some(&Preset::AutoMix.transition())).unwrap();
        assert_eq!(via_plan, wash.blend);
    }
}
