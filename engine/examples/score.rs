//! Scores the engine on test lists with known answers (a "truth" column).
//! score A.csv B.csv [--parity] [--pairs]
use onelist_engine::{model::{Bucket, Options}, Mapping, Session};
use std::{collections::HashMap, time::Instant};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parity = args.iter().any(|a| a == "--parity");
    let mut s = Session::new();
    let mut truth: Vec<String> = vec![];
    for f in args.iter().filter(|a| !a.starts_with("--")) {
        let t = std::fs::read_to_string(f).expect("read list");
        truth.extend(t.lines().skip(1).map(|l| l.split(',').next().unwrap().to_string()));
        s.load_native(f, &t).unwrap();
    }
    let m = Mapping { first: Some(1), last: Some(2), email: Some(3), phone: Some(4), address: Some(5), full: None };
    let t = Instant::now();
    let o = s.run_native(vec![m.clone(), m], Options { parity }).unwrap();
    let ms = t.elapsed().as_secs_f64() * 1e3;
    if args.iter().any(|a| a == "--pairs") {
        for p in &o.pairs { println!("{},{},{},{:?}", p.a, p.b, p.p, p.bucket); }
        return;
    }
    let mut c: HashMap<&str, usize> = HashMap::new();
    truth.iter().for_each(|t| *c.entry(t).or_default() += 1);
    let total: usize = c.values().map(|v| v * (v - 1) / 2).sum();
    let g = |b: Bucket| { let v: Vec<_> = o.pairs.iter().filter(|p| p.bucket == b).collect(); (v.len(), v.iter().filter(|p| truth[p.a] == truth[p.b]).count()) };
    let (mg, rv, hh) = (g(Bucket::Merge), g(Bucket::Review), g(Bucket::Household));
    println!("rows {:6} dupes {:5} | auto {:5} right {:.3} found {:.3} | review {:5} (real {:4}) found after {:.3} | household {:4} (missed {}) | {:.0} ms, {} compared",
        truth.len(), total, mg.0, mg.1 as f64 / mg.0.max(1) as f64, mg.1 as f64 / total as f64, rv.0, rv.1, (mg.1 + rv.1) as f64 / total as f64, hh.0, hh.1, ms, o.compared);
}
