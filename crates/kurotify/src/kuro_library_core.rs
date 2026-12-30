//! Collection tools. Inputs are metadata, outputs are row indices. No I/O.
use std::collections::{BTreeMap, BinaryHeap, HashSet, VecDeque};

#[derive(Clone, Copy, Debug, Default)]
pub struct Row<'a> {
    pub id: &'a str,
    pub title: &'a str,
    /// Primary artist URI, or the artist display name if the URI is unavailable.
    pub artist: &'a str,
    pub duration_ms: u64,
    pub eligible: bool,
}

/// Gregorian year/month/day with the exact precision supplied by the source.
pub fn release_date(input: &str) -> Option<&str> {
    let s = input.trim();
    let b = s.as_bytes();
    if !matches!(b.len(), 4 | 7 | 10) || !b[..4].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let y: u16 = s[..4].parse().ok()?;
    if y == 0 {
        return None;
    }
    if b.len() == 4 {
        return Some(s);
    }
    if b[4] != b'-' || !b[5..7].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let m: u8 = s[5..7].parse().ok()?;
    if !(1..=12).contains(&m) {
        return None;
    }
    if b.len() == 7 {
        return Some(s);
    }
    if b[7] != b'-' || !b[8..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let d: u8 = s[8..].parse().ok()?;
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let max = match m {
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (d > 0 && d <= max).then_some(s)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        let n = n as u64;
        let threshold = n.wrapping_neg() % n;
        loop {
            let val = self.next();
            if val >= threshold {
                return (val % n) as usize;
            }
        }
    }
    fn mix<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            let j = self.below(i + 1);
            values.swap(i, j);
        }
    }
}

fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn artist(s: &str) -> String {
    let s = s.trim();
    if s.starts_with("spotify:artist:") {
        s.to_owned()
    } else {
        norm(s)
    }
}
fn candidates<'a>(rows: &'a [Row<'a>]) -> impl Iterator<Item = usize> + 'a {
    let mut ids = HashSet::new();
    rows.iter().enumerate().filter_map(move |(i, r)| {
        (r.eligible && (r.id.trim().is_empty() || ids.insert(r.id.trim()))).then_some(i)
    })
}

/// Selects uniformly among distinct eligible recordings not in recent, then relaxes
/// oldest history exclusions first. Randomness is for music ordering, not security.
pub fn random_pick(rows: &[Row<'_>], recent: &[&str], seed: u64) -> Option<usize> {
    let recent: BTreeMap<_, _> = recent
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let s = s.trim();
            (!s.is_empty()).then_some((s, i + 1))
        })
        .collect();
    let mut best = usize::MAX;
    let mut ties = 0;
    let mut selected = None;
    let mut rng = Rng(seed);
    for i in candidates(rows) {
        let rank = recent.get(rows[i].id.trim()).copied().unwrap_or(0);
        if rank < best {
            best = rank;
            ties = 0;
        }
        if rank == best {
            ties += 1;
            if rng.below(ties) == 0 {
                selected = Some(i);
            }
        }
    }
    selected
}

/// Draw a distinct pass through all eligible tracks. Favor the most populated eligible
/// artist bucket to avoid starving the minority at the end. Ties and bucket contents
/// are randomized. Reuse an artist early only if all available artists are cooling down.
/// Tracks already in recent are placed in a second phase; they are not silently lost.
pub fn true_shuffle(rows: &[Row<'_>], artist_gap: usize, recent: &[&str], seed: u64) -> Vec<usize> {
    let recent: HashSet<_> = recent
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let gap = artist_gap.min(rows.len());
    let mut rng = Rng(seed);
    let mut out = Vec::new();
    let mut key_to_bucket = BTreeMap::new();
    let mut buckets: Vec<[Vec<usize>; 2]> = Vec::new();
    for i in candidates(rows) {
        let key = artist(rows[i].artist);
        let idx = if key.is_empty() {
            buckets.len()
        } else {
            *key_to_bucket.entry(key).or_insert(buckets.len())
        };
        if idx == buckets.len() {
            buckets.push([Vec::new(), Vec::new()]);
        }
        buckets[idx][usize::from(recent.contains(rows[i].id.trim()))].push(i);
    }
    let mut last: Vec<Option<usize>> = vec![None; buckets.len()];
    for phase in 0..2 {
        let mut ready = BinaryHeap::new();
        let mut cooling = BinaryHeap::new(); // earliest release first
        for (k, groups) in buckets.iter_mut().enumerate() {
            let b = &mut groups[phase];
            if !b.is_empty() {
                rng.mix(b);
                let entry = (b.len(), rng.next(), k);
                match last[k].map(|n| n.saturating_add(gap).saturating_add(1)) {
                    Some(t) if t > out.len() => cooling.push((std::cmp::Reverse(t), entry)),
                    _ => ready.push(entry),
                }
            }
        }
        while !ready.is_empty() || !cooling.is_empty() {
            while cooling.peek().is_some_and(|(t, _)| t.0 <= out.len()) {
                ready.push(cooling.pop().unwrap().1);
            }
            let (_, _, k) = ready.pop().unwrap_or_else(|| cooling.pop().unwrap().1);
            last[k] = Some(out.len());
            out.push(buckets[k][phase].pop().unwrap());
            let n = buckets[k][phase].len();
            if n > 0 {
                cooling.push((
                    std::cmp::Reverse(out.len().saturating_add(gap)),
                    (n, rng.next(), k),
                ));
            }
        }
    }
    out
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Match {
    SameId,
    SimilarMetadata,
}
#[derive(Debug, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub kind: Match,
    pub rows: Vec<usize>,
}
/// Never removes rows. Exact repeated IDs and tentative alternate-edition candidates
/// are reported separately. Keep editions such as "Live" and "Remix" distinct.
pub fn duplicates(rows: &[Row<'_>]) -> Vec<DuplicateGroup> {
    let mut exact: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut fuzzy: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        let id = r.id.trim();
        let first = if id.is_empty() {
            true
        } else {
            let v = exact.entry(id).or_default();
            v.push(i);
            v.len() == 1
        };
        if first && r.duration_ms > 0 && !r.title.trim().is_empty() && !r.artist.trim().is_empty() {
            fuzzy
                .entry((norm(r.title), artist(r.artist)))
                .or_default()
                .push(i);
        }
    }
    let mut out: Vec<_> = exact
        .into_values()
        .filter(|v| v.len() > 1)
        .map(|rows| DuplicateGroup {
            kind: Match::SameId,
            rows,
        })
        .collect();
    for mut ix in fuzzy.into_values() {
        ix.sort_by_key(|&i| (rows[i].duration_ms, i));
        let mut q: VecDeque<_> = ix.into();
        while let Some(i) = q.pop_front() {
            let mut group = vec![i];
            while q
                .front()
                .is_some_and(|&j| rows[j].duration_ms - rows[i].duration_ms <= 2000)
            {
                group.push(q.pop_front().unwrap());
            }
            if group.len() > 1 {
                group.sort_unstable();
                out.push(DuplicateGroup {
                    kind: Match::SimilarMetadata,
                    rows: group,
                });
            }
        }
    }
    out.sort_by_key(|g| (g.kind == Match::SimilarMetadata, g.rows[0]));
    out
}
