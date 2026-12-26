//! Fellegi-Sunter record matching, the statistical model Splink uses.
//!
//! For each field: how often do true matches agree (m, fixed below) versus how
//! often do two random rows agree (u, measured from the uploaded lists)?
use crate::clean::{jaro_winkler, Name, Nicknames};
use std::collections::HashMap;

pub const FIELDS: usize = 5; // first, last, email, phone, address
pub const MERGE_AT: f64 = 0.99;
pub const REVIEW_AT: f64 = 0.05;
const MAX_BLOCK: usize = 500;
const PLACEHOLDER_ROWS: usize = 20;
const SAMPLE: usize = 1_000_000;

/// m[field][level]; level 0 is "different", higher is closer.
const M: [&[f64]; FIELDS] = [&[0.15, 0.08, 0.12, 0.65], &[0.04, 0.08, 0.88], &[0.25, 0.05, 0.7], &[0.15, 0.85], &[0.15, 0.05, 0.8]];

#[derive(Default, Clone)]
pub struct Rec {
    pub name: Name,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
}

impl Rec {
    fn get(&self, f: usize) -> Option<&str> {
        match f {
            0 => self.name.first.as_deref(),
            1 => self.name.last.as_deref(),
            2 => self.email.as_deref(),
            3 => self.phone.as_deref(),
            _ => self.address.as_deref(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bucket {
    Merge,
    Review,
    Household,
}

#[derive(Clone, Debug)]
pub struct Pair {
    pub a: usize,
    pub b: usize,
    pub p: f64,
    pub bucket: Bucket,
    /// -1 = missing on one side, 0 = different, top = same
    pub levels: [i8; FIELDS],
}

#[derive(Default)]
pub struct Outcome {
    pub pairs: Vec<Pair>,
    pub notices: Vec<String>,
    pub compared: usize,
}

/// `parity` turns off this project's own refinements so results can be compared with Splink's.
#[derive(Default, Clone, Copy)]
pub struct Options {
    pub parity: bool,
}

fn first_word(s: &str) -> &str {
    s.split(' ').next().unwrap_or("")
}

struct Levels {
    nick: Nicknames,
    opt: Options,
}

impl Levels {
    fn level(&self, f: usize, x: &Rec, y: &Rec) -> i8 {
        let (Some(a), Some(b)) = (x.get(f), y.get(f)) else { return -1 };
        let top = M[f].len() as i8 - 1;
        if a == b {
            return top;
        }
        match f {
            0 => {
                let g = self.nick.groups(b);
                if self.nick.groups(a).iter().any(|i| g.contains(i)) {
                    return top;
                }
                if !self.opt.parity && (a.len() == 1 || b.len() == 1) {
                    return (a.as_bytes()[0] == b.as_bytes()[0]) as i8; // "J" and "John"
                }
                let s = jaro_winkler(a, b);
                if s >= 0.9 { 2 } else if s >= 0.8 { 1 } else { 0 }
            }
            1 => (jaro_winkler(a, b) >= 0.92) as i8,
            2 => {
                // jo.lee56@ and jo.lee9@ are two accounts, not a typo.
                let digits = |s: &str| s.bytes().filter(u8::is_ascii_digit).collect::<Vec<_>>();
                (jaro_winkler(a, b) >= 0.95 && (self.opt.parity || digits(a) == digits(b))) as i8
            }
            4 => {
                // 12 Oak St and 14 Oak St are neighbours, not a typo.
                let number_ok = self.opt.parity || first_word(a) == first_word(b);
                (number_ok && jaro_winkler(a, b) >= 0.95) as i8
            }
            _ => 0,
        }
    }
}

/// A high score isn't enough when the first names only look alike: Maria and Mary at
/// one address may be mother and daughter. Without a matching email, a person decides.
fn safe_to_merge(x: &Rec, y: &Rec, levels: &[i8; FIELDS]) -> bool {
    let same_first = levels[0] == M[0].len() as i8 - 1;
    x.name.suffix == y.name.suffix && x.name.couple == y.name.couple && levels[0] != 0 && (same_first || levels[2] >= 1)
}

fn blocks(recs: &[Rec], nick: &Nicknames) -> (Vec<(u32, u32)>, usize) {
    let mut map: HashMap<(u8, String), Vec<u32>> = HashMap::new();
    for (i, r) in recs.iter().enumerate() {
        let i = i as u32;
        let mut put = |k: u8, v: String| {
            let e = map.entry((k, v)).or_default();
            if e.last() != Some(&i) {
                e.push(i);
            }
        };
        for f in 2..FIELDS {
            if let Some(v) = r.get(f) {
                put(f as u8, v.into());
            }
        }
        if let (Some(f), Some(l)) = (r.get(0), r.get(1)) {
            let l2: String = l.chars().take(2).collect();
            put(10, format!("{l}|{}", f.chars().next().unwrap_or(' ')));
            put(11, format!("{f}|{l2}"));
            for g in nick.groups(f) {
                put(12, format!("{l}|{g}"));
                put(13, format!("{g}|{l2}"));
            }
        } else if let Some(v) = r.get(1).or(r.get(0)) {
            put(14, v.into());
        }
    }
    let (mut out, mut skipped) = (Vec::new(), 0);
    for v in map.values() {
        if v.len() > MAX_BLOCK {
            skipped += 1;
            continue;
        }
        for i in 0..v.len() {
            for j in i + 1..v.len() {
                out.push((v[i], v[j]));
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    (out, skipped)
}

pub fn find_pairs(mut recs: Vec<Rec>, opt: Options) -> Outcome {
    let n = recs.len();
    let mut out = Outcome::default();
    if n < 2 {
        return out;
    }
    // A phone or email on many rows is a placeholder or an office line, not a person.
    if !opt.parity {
        for f in [2, 3] {
            let mut c: HashMap<String, usize> = HashMap::new();
            for r in &recs {
                if let Some(v) = r.get(f) {
                    *c.entry(v.into()).or_default() += 1;
                }
            }
            c.retain(|_, k| *k > PLACEHOLDER_ROWS);
            if !c.is_empty() {
                for r in recs.iter_mut() {
                    let slot = if f == 2 { &mut r.email } else { &mut r.phone };
                    if slot.as_ref().is_some_and(|v| c.contains_key(v)) {
                        *slot = None;
                    }
                }
                let mut v: Vec<_> = c.into_iter().collect();
                v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                let what = if f == 2 { "email" } else { "phone number" };
                for (val, k) in v.into_iter().take(3) {
                    out.notices.push(format!("The {what} {val} is on {k} rows, so it wasn’t used to match people."));
                }
            }
        }
    }

    let lv = Levels { nick: Nicknames::new(), opt };
    let mut u: Vec<Vec<f64>> = M.iter().map(|m| vec![0.0; m.len()]).collect();
    let mut seen = [0f64; FIELDS];
    {
        let mut add = |i: usize, j: usize| {
            for f in 0..FIELDS {
                let l = lv.level(f, &recs[i], &recs[j]);
                if l >= 0 {
                    u[f][l as usize] += 1.0;
                    seen[f] += 1.0;
                }
            }
        };
        if n * (n - 1) / 2 <= SAMPLE {
            for i in 0..n {
                for j in i + 1..n {
                    add(i, j);
                }
            }
        } else {
            let mut s: u64 = 0x9E37_79B9_7F4A_7C15; // fixed seed: same lists, same answer
            let mut next = |k: usize| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                (s % k as u64) as usize
            };
            for _ in 0..SAMPLE {
                let (i, j) = (next(n), next(n));
                if i != j {
                    add(i, j);
                }
            }
        }
    }
    let mut counts: Vec<HashMap<String, f64>> = vec![HashMap::new(); 2];
    let mut group_counts: HashMap<u16, f64> = HashMap::new();
    let mut filled = [0f64; FIELDS];
    for f in 0..FIELDS {
        let mut c: HashMap<&str, f64> = HashMap::new();
        for r in &recs {
            if let Some(v) = r.get(f) {
                *c.entry(v).or_default() += 1.0;
                filled[f] += 1.0;
                if f == 0 {
                    for g in lv.nick.groups(v) {
                        *group_counts.entry(*g).or_default() += 1.0;
                    }
                }
            }
        }
        let top = u[f].len() - 1;
        for l in 0..=top {
            u[f][l] = u[f][l].max(0.5) / seen[f].max(1.0);
        }
        if f > 0 && filled[f] > 1.0 {
            // Exact agreement can be counted instead of sampled.
            let same: f64 = c.values().map(|k| k * (k - 1.0) / 2.0).sum();
            u[f][top] = same.max(0.5) / (filled[f] * (filled[f] - 1.0) / 2.0);
        }
        if f < 2 {
            counts[f] = c.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        }
    }

    let prior = (0.35 / n as f64).min(0.1);
    let base = (prior / (1.0 - prior)).ln();
    let (cand, skipped) = blocks(&recs, &lv.nick);
    out.compared = cand.len();
    if skipped > 0 {
        out.notices.push(format!("{skipped} very common values, such as one address on more than {MAX_BLOCK} rows, weren’t used to look for matches."));
    }
    for (a, b) in cand {
        let (a, b) = (a as usize, b as usize);
        let (x, y) = (&recs[a], &recs[b]);
        let mut odds = base;
        let mut levels = [-1i8; FIELDS];
        for f in 0..FIELDS {
            let l = lv.level(f, x, y);
            levels[f] = l;
            if l < 0 {
                continue;
            }
            let l = l as usize;
            let mut uu = u[f][l];
            if !opt.parity && f < 2 && l == M[f].len() - 1 {
                // Sharing a rare name says more than sharing a common one.
                let own = |r: &Rec| counts[f].get(r.get(f).unwrap_or("")).copied().unwrap_or(1.0);
                let mut k = own(x).max(own(y));
                if f == 0 {
                    let gy = lv.nick.groups(y.get(0).unwrap_or(""));
                    for g in lv.nick.groups(x.get(0).unwrap_or("")).iter().filter(|g| gy.contains(g)) {
                        k = k.max(group_counts[g]);
                    }
                }
                uu = k.max(2.0) / filled[f];
            }
            odds += (M[f][l] / uu).ln();
        }
        let p = 1.0 / (1.0 + (-odds).exp());
        let suffix_clash = matches!((&x.name.suffix, &y.name.suffix), (Some(s), Some(t)) if s != t);
        let bucket = if (levels[0] == 0 && levels[2] < 1) || suffix_clash {
            // Same home, clearly different first name: a relative, never an automatic merge.
            if p < 0.5 {
                continue;
            }
            Bucket::Household
        } else if p < REVIEW_AT {
            continue;
        } else if p >= MERGE_AT && (opt.parity || safe_to_merge(x, y, &levels)) {
            Bucket::Merge
        } else {
            Bucket::Review
        };
        out.pairs.push(Pair { a, b, p, bucket, levels });
    }
    out.pairs.sort_by(|x, y| y.p.total_cmp(&x.p).then((x.a, x.b).cmp(&(y.a, y.b))));
    out
}

/// Groups rows into people. `same` pairs come first, then automatic merges, strongest first.
/// A merge that would put a `never` pair together is refused.
pub fn cluster(n: usize, same: &[(usize, usize)], auto: &[(usize, usize)], never: &[(usize, usize)]) -> (Vec<usize>, usize) {
    let mut id: Vec<usize> = (0..n).collect();
    let mut members: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    let mut no: HashMap<usize, Vec<usize>> = HashMap::new();
    for &(a, b) in never {
        no.entry(a).or_default().push(b);
        no.entry(b).or_default().push(a);
    }
    let mut refused = 0;
    for &(a, b) in same.iter().chain(auto) {
        let (mut x, mut y) = (id[a], id[b]);
        if x == y {
            continue;
        }
        if members[x].len() < members[y].len() {
            std::mem::swap(&mut x, &mut y);
        }
        if members[y].iter().any(|m| no.get(m).is_some_and(|v| v.iter().any(|o| id[*o] == x))) {
            refused += 1;
            continue;
        }
        let moved = std::mem::take(&mut members[y]);
        for &m in &moved {
            id[m] = x;
        }
        members[x].extend(moved);
    }
    (id, refused)
}
