// SPDX-License-Identifier: MIT
// Pure functions shared by the native UI and offline tests for AutoGenre EQ,
// BetterEqualizer precision stepping, and Dynamic Island Visualizer physics.
pub const EDGES: [f32; 10] = [30., 68., 132., 260., 505., 990., 1950., 3820., 7500., 15000.];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Bass,
    Guitars,
    Pop,
    Acoustic,
    Voice,
}

impl Family {
    pub fn label(self, russian: bool) -> &'static str {
        match (self, russian) {
            (Self::Bass, true) => "Бас / Электроника",
            (Self::Bass, false) => "Bass / Electronic",
            (Self::Guitars, true) => "Рок / Гитары",
            (Self::Guitars, false) => "Rock / Guitars",
            (Self::Pop, true) => "Поп / R&B",
            (Self::Pop, false) => "Pop / R&B",
            (Self::Acoustic, true) => "Акустика / Джаз",
            (Self::Acoustic, false) => "Acoustic / Jazz",
            (Self::Voice, true) => "Речь / Подкаст",
            (Self::Voice, false) => "Voice / Podcast",
        }
    }
}

pub fn family(tag: &str) -> Option<Family> {
    // Match whole words across English and Russian metadata/Spotify descriptors.
    for word in tag.split(|c: char| !c.is_alphanumeric()) {
        let f = match word.to_lowercase().as_str() {
            "hiphop" | "hop" | "rap" | "trap" | "phonk" | "drill" | "edm" | "house" | "techno"
            | "electronic" | "electronica" | "dubstep" | "dnb" | "trance" | "club" | "dance"
            | "synthwave" | "bass" | "рэп" | "хип" | "фонк" | "электроника" | "техно" | "хаус" => {
                Family::Bass
            }
            "rock" | "punk" | "metal" | "grunge" | "indie" | "alternative" | "shoegaze" | "emo"
            | "postpunk" | "рок" | "метал" | "панк" | "инди" => Family::Guitars,
            "pop" | "rnb" | "soul" | "funk" | "disco" | "kpop" | "jpop" | "synthpop" | "lofi"
            | "chill" | "поп" | "соул" | "фанк" => Family::Pop,
            "acoustic" | "folk" | "jazz" | "classical" | "chamber" | "piano" | "orchestral"
            | "ambient" | "blues" | "акустика" | "джаз" | "классика" | "фолк" => Family::Acoustic,
            "speech" | "spoken" | "podcast" | "audiobook" | "talk" | "подкаст" | "аудиокнига" => {
                Family::Voice
            }
            _ => continue,
        };
        return Some(f);
    }
    None
}

pub fn family_from_tags(tags: &[String]) -> Option<Family> {
    for tag in tags {
        if let Some(f) = family(tag) {
            return Some(f);
        }
    }
    None
}

// Broad, modest musical trims added non-destructively on top of the user's base curve.
pub fn color(f: Family) -> [f32; 12] {
    match f {
        Family::Bass => [0.6, 1.3, 0.9, 0.3, -0.4, -0.4, 0., 0., 0.2, 0.5, 0.4, 0.1],
        Family::Guitars => [0., 0.4, 0.4, 0., -0.3, -0.4, 0., 0.5, 0.9, 0.5, 0.2, 0.],
        Family::Pop => [-0.2, 0.3, 0.4, 0.2, 0., 0.2, 0.4, 0.6, 0.5, 0.4, 0.3, 0.2],
        Family::Acoustic => [0., 0., 0.1, 0.3, 0.3, 0., 0., 0.2, 0.4, 0.2, 0.3, 0.3],
        Family::Voice => [-1.5, -1.3, -0.9, -0.4, -0.4, 0., 0.3, 0.7, 1.2, 0.5, 0., -0.2],
    }
}

pub fn combine_with_bass(base: [f32; 12], f: Option<Family>, bass_boost: f32, limit: f32) -> [f32; 12] {
    let offset = f.map(color).unwrap_or([0.; 12]);
    let bb = if bass_boost.is_finite() { bass_boost.clamp(0., 6.) } else { 0. };
    // Smooth low-shelf Bass Boost curve across 30/60/95/150/250 Hz.
    let bass_curve = [bb, bb * 0.92, bb * 0.72, bb * 0.42, bb * 0.16, 0., 0., 0., 0., 0., 0., 0.];
    std::array::from_fn(|i| (base[i] + offset[i] + bass_curve[i]).clamp(-limit, limit))
}

pub fn combine(base: [f32; 12], f: Option<Family>, limit: f32) -> [f32; 12] {
    combine_with_bass(base, f, 0., limit)
}

pub fn adjust(value: f32, dir: i8, limit: f32) -> f32 {
    ((value * 10.).round() + f32::from(dir.signum())).clamp(-10. * limit, 10. * limit) / 10.
}

/// Parses a user-typed dB string (accepts `.` or `,` decimal separator and Unicode minus).
pub fn parse_db(input: &str, limit: f32) -> Option<f32> {
    let cleaned = input
        .trim()
        .replace('−', "-")
        .replace(',', ".")
        .trim_end_matches("dB")
        .trim_end_matches("db")
        .trim()
        .to_owned();
    let v: f32 = cleaned.parse().ok()?;
    v.is_finite()
        .then(|| ((v * 10.).round() / 10.).clamp(-limit, limit))
}

pub fn bar(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0., 1.)
    } else {
        0.
    }
}

/// Adaptive dynamic-range + transient processor for the 9-band Dynamic Island Visualizer.
/// Compensates pink-noise spectral tilt, tracks rolling loudness (AGC), and boosts beat onsets
/// so both quiet acoustic tracks and heavily compressed loud tracks dance expressively.
#[derive(Clone, Debug)]
pub struct IslandDynamics {
    env_peak: f32,
    band_avg: [f32; 9],
    prev_db: [f32; 9],
    primed: bool,
}

impl Default for IslandDynamics {
    fn default() -> Self {
        Self {
            env_peak: -24.,
            band_avg: [-54.; 9],
            prev_db: [-90.; 9],
            primed: false,
        }
    }
}

impl IslandDynamics {
    /// Compensates music's natural ~3 dB/octave bass-to-treble slope so all 9 bars stay balanced.
    const TILT_DB: [f32; 9] = [-5.5, -2.5, 0.0, 2.5, 5.0, 7.5, 10.0, 12.5, 15.0];

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Maps fresh instant dB bands (`-90..=0`) into lively `0..=1` target heights.
    pub fn process(&mut self, raw_db: &[f32; 9], dt: f32) -> [f32; 9] {
        let dt = dt.clamp(0.008, 0.15);
        let mut tilted = [0.0f32; 9];
        let mut frame_max = -90.0f32;
        for i in 0..9 {
            let db = if raw_db[i].is_finite() { raw_db[i].clamp(-90., 0.) } else { -90. };
            // Keep true silence silent even after treble tilt boost.
            let t = if db <= -78. { -90. } else { (db + Self::TILT_DB[i]).clamp(-90., 4.) };
            tilted[i] = t;
            if t > frame_max {
                frame_max = t;
            }
        }

        if frame_max <= -72. {
            self.primed = false;
            self.prev_db = tilted;
            return [0.; 9];
        }

        if !self.primed {
            self.env_peak = frame_max.clamp(-42., 2.);
            self.band_avg = tilted;
            self.prev_db = tilted;
            self.primed = true;
        } else {
            // Fast upward AGC attack, slow gentle decay so quiet verses still breathe.
            let alpha_peak = if frame_max > self.env_peak {
                1. - (-dt / 0.07).exp()
            } else {
                1. - (-dt / 2.4).exp()
            };
            self.env_peak = (self.env_peak + (frame_max - self.env_peak) * alpha_peak).clamp(-42., 2.);
        }

        let alpha_avg = 1. - (-dt / 0.55).exp();
        let mut raw_out = [0.0f32; 9];
        // Tight 28 dB window below recent track peak gives huge visual contrast.
        let floor_db = self.env_peak - 28.0;
        let ceiling_db = self.env_peak + 1.5;
        let span = (ceiling_db - floor_db).max(12.0);
        // Smooth silence gate so fade-outs drop cleanly to resting dots.
        let gate = ((frame_max + 62.0) / 16.0).clamp(0.0, 1.0);

        for i in 0..9 {
            let t = tilted[i];
            let norm = ((t - floor_db) / span).clamp(0.0, 1.0);
            // Steep power curve pushes background down (~0.15) while keeping hits tall (~0.95).
            let level_part = norm.powf(2.25);
            // Local contrast above this band's 0.55s rolling mean: extracts beats even on brickwalled tracks!
            let lift = ((t - self.band_avg[i]) / 9.5).clamp(0.0, 1.0).powf(1.15);
            // Instantaneous transient attack (kick / snare / hi-hat / vocal syllable).
            let onset = ((t - self.prev_db[i]) / 7.0).clamp(0.0, 1.0);

            let combined = (level_part * 0.56 + lift * 0.50 + onset * 0.34).clamp(0.0, 1.0) * gate;
            raw_out[i] = combined;

            self.band_avg[i] += (t - self.band_avg[i]) * alpha_avg;
            self.prev_db[i] = t;
        }

        // Tiny 4% neighbor coupling keeps motion organic without blurring individual beats.
        let mut out = [0.0f32; 9];
        for i in 0..9 {
            let left = if i > 0 { raw_out[i - 1] } else { raw_out[i] };
            let right = if i < 8 { raw_out[i + 1] } else { raw_out[i] };
            out[i] = bar(raw_out[i] * 0.92 + (left + right) * 0.04);
        }
        out
    }
}

/// Snappy beat-reactive spring physics step for Dynamic Island Visualizer bars.
pub fn step_physics(current: &mut [f32; 9], velocity: &mut [f32; 9], target: &[f32; 9], dt: f32) {
    let dt = dt.clamp(0.004, 0.05);
    for i in 0..9 {
        let t = bar(target[i]);
        let x = current[i];
        let v = velocity[i];
        // Punchy upward kick response, crisp fall between beats so fast tempos stay lively.
        let stiffness = if t > x { 520. } else { 210. };
        let damping = if t > x { 28. } else { 21. };
        let acc = stiffness * (t - x) - damping * v;
        let nv = v + acc * dt;
        let nx = (x + nv * dt).clamp(0., 1.);
        current[i] = nx;
        velocity[i] = if nx <= 0. && nv < 0. { 0. } else { nv };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tagged_and_untagged() {
        assert_eq!(family("Alternative Rock; Electronic"), Some(Family::Guitars));
        assert_eq!(family("HIP-HOP"), Some(Family::Bass));
        assert_eq!(family("Hardcore classical"), Some(Family::Acoustic));
        assert_eq!(family("russian phonk"), Some(Family::Bass));
        assert_eq!(family("synthpop"), Some(Family::Pop));
        assert_eq!(family(""), None);
        assert_eq!(family("rocketry"), None);
    }
    #[test]
    fn color_is_nondestructive_and_bounded() {
        let src = [6.; 12];
        let mut out = combine(src, Some(Family::Bass), 6.);
        assert!(out.iter().all(|&x| x <= 6. && x >= -6.));
        assert_eq!(src, [6.; 12]);
        out[0] = 0.;
        assert_eq!(combine(src, None, 6.), src);
        assert_ne!(out, src);
    }
    #[test]
    fn exact_steps_and_parse_db_work() {
        assert_eq!(adjust(1.2, 1, 6.), 1.3);
        assert_eq!(adjust(1.3, -1, 6.), 1.2);
        assert_eq!(adjust(6., 1, 6.), 6.);
        assert_eq!(parse_db(" 2,45 dB ", 6.), Some(2.5));
        assert_eq!(parse_db("−3.2", 6.), Some(-3.2));
        assert_eq!(parse_db("99", 6.), Some(6.0));
        assert_eq!(parse_db("abc", 6.), None);
    }
    #[test]
    fn synthetic_level_envelopes_and_physics_are_bounded() {
        assert!(EDGES.windows(2).all(|x| x[0] < x[1]));
        let pulse = [0., 0.1, 0.8, 1.4, 0.5, 0., f32::NAN, -0.1].map(bar);
        assert_eq!(pulse, [0., 0.1, 0.8, 1., 0.5, 0., 0., 0.]);
        let mut cur = [0.; 9];
        let mut vel = [0.; 9];
        let target = [0.8; 9];
        for _ in 0..30 {
            step_physics(&mut cur, &mut vel, &target, 1. / 60.);
        }
        assert!(cur.iter().all(|&v| v > 0.5 && v <= 1.0));
    }
    #[test]
    fn island_dynamics_gives_lively_contrast_on_loud_beats_and_drops_on_silence() {
        let mut dyn_fx = IslandDynamics::default();
        // Steady loud background (typical compressed mix before a kick hit)
        let steady = [-12., -14., -16., -18., -20., -22., -25., -28., -31.];
        let mut calm = [0.; 9];
        for _ in 0..45 {
            calm = dyn_fx.process(&steady, 1. / 60.);
        }
        // Sudden kick + snare hit (+7 dB on bass and mids)
        let mut hit = steady;
        hit[0] += 7.;
        hit[1] += 7.;
        hit[4] += 7.;
        let punch = dyn_fx.process(&hit, 1. / 60.);
        assert!(punch[1] > calm[1] + 0.25, "kick should jump clearly: calm={} punch={}", calm[1], punch[1]);
        assert!(punch[4] > calm[4] + 0.25, "snare/vocal should jump clearly: calm={} punch={}", calm[4], punch[4]);
        // Silence drops completely to 0
        let silent = dyn_fx.process(&[-90.; 9], 1. / 60.);
        assert_eq!(silent, [0.; 9]);
    }
}
