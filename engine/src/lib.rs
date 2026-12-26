//! OneList engine: load one or two CSVs, find the same people, export one clean list.
pub mod clean;
pub mod model;

use clean::fold;
use model::{Bucket, Options, Rec};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use wasm_bindgen::prelude::*;

type Res<T> = Result<T, String>;

/// Which column holds what. Same order as `ROLE_NAMES`.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Mapping {
    pub first: Option<usize>,
    pub last: Option<usize>,
    pub full: Option<usize>,
    pub email: Option<usize>,
    pub phone: Option<usize>,
    pub address: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Role {
    First,
    Last,
    Full,
    Email,
    Phone,
    Address,
}
use Role::*;
const ROLES: [Role; 6] = [First, Last, Full, Email, Phone, Address];

impl Mapping {
    fn col(&self, r: Role) -> Option<usize> {
        match r {
            First => self.first,
            Last => self.last,
            Full => self.full,
            Email => self.email,
            Phone => self.phone,
            Address => self.address,
        }
    }
    fn role(&self, c: usize) -> Option<Role> {
        ROLES.into_iter().find(|r| self.col(*r) == Some(c))
    }
}

struct Table {
    name: String,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    lines: Vec<u64>,
    map: Mapping,
}

fn sniff(text: &str) -> u8 {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let (mut quoted, mut n) = (false, [0usize; 4]);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => n[0] += 1,
            ';' if !quoted => n[1] += 1,
            '\t' if !quoted => n[2] += 1,
            '|' if !quoted => n[3] += 1,
            _ => {}
        }
    }
    let best = (0..4).rev().max_by_key(|i| n[*i]).unwrap_or(0);
    b",;\t|"[best]
}

fn parse(name: &str, text: &str) -> Res<Table> {
    // Windows line endings make the CSV reader report line numbers one too low.
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let text = text.as_str();
    let mut rd = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(sniff(text)).from_reader(text.as_bytes());
    let (mut headers, mut rows, mut lines): (Vec<String>, Vec<Vec<String>>, Vec<u64>) = Default::default();
    for r in rd.records() {
        let r = r.map_err(|e| format!("{name} couldn’t be read as a CSV: {e}"))?;
        if r.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        if headers.is_empty() {
            headers = r.iter().map(|c| c.trim().to_string()).collect();
        } else {
            lines.push(r.position().map_or(0, |p| p.line()));
            rows.push(r.iter().map(|c| c.trim().to_string()).collect());
        }
    }
    if rows.is_empty() {
        return Err(format!("{name} has no rows under its header row."));
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0).max(headers.len());
    headers.resize(width, String::new());
    let mut used = HashSet::new();
    for (i, h) in headers.iter_mut().enumerate() {
        if h.is_empty() {
            *h = format!("Column {}", i + 1);
        }
        let base = h.clone();
        let mut k = 2;
        while !used.insert(h.to_lowercase()) {
            *h = format!("{base} ({k})");
            k += 1;
        }
    }
    for r in rows.iter_mut() {
        r.resize(width, String::new());
    }
    let map = guess(&headers);
    Ok(Table { name: name.into(), headers, rows, lines, map })
}

pub fn guess(headers: &[String]) -> Mapping {
    let h: Vec<String> = headers.iter().map(|h| fold(h).replace(' ', "")).collect();
    let find = |exact: &[&str], part: &[&str], not: &[&str]| {
        h.iter().position(|x| exact.contains(&x.as_str())).or_else(|| h.iter().position(|x| part.iter().any(|p| x.contains(p)) && !not.iter().any(|p| x.contains(p))))
    };
    let mut m = Mapping {
        first: find(&["first", "firstname", "fname", "given", "givenname"], &["firstname", "givenname"], &["spouse", "partner"]),
        last: find(&["last", "lastname", "lname", "surname", "familyname"], &["lastname", "surname", "familyname"], &["spouse", "partner"]),
        full: None,
        email: find(&["email", "emailaddress"], &["email"], &["optin", "optout", "status", "date", "consent", "type"]),
        phone: find(&["phone", "phonenumber", "mobile", "cell"], &["phone", "mobile", "cell", "telephone"], &["type", "optin", "optout", "consent"]),
        address: find(&["address", "streetaddress", "address1", "street", "mailingaddress"], &["address", "street", "addr"], &["email", "ip", "2", "type"]),
    };
    if m.first.is_none() || m.last.is_none() {
        let full = find(&["name", "fullname", "contactname", "contact", "displayname"], &["fullname", "donorname", "volunteername", "membername", "contactname"], &[]);
        if full.is_some() {
            (m.first, m.last, m.full) = (None, None, full);
        }
    }
    m
}

enum Src {
    Role(Role),
    Named(Vec<Option<usize>>), // column in each list
}

#[wasm_bindgen]
#[derive(Default)]
pub struct Session {
    tables: Vec<Table>,
    rows: Vec<(usize, usize)>, // (list, row)
    pairs: Vec<model::Pair>,
    ids: Vec<usize>,
}

impl Session {
    fn cell(&self, i: usize, c: usize) -> &str {
        let (t, r) = self.rows[i];
        &self.tables[t].rows[r][c]
    }

    fn role_value(&self, i: usize, role: Role) -> String {
        let m = &self.tables[self.rows[i].0].map;
        let get = |r: Role| m.col(r).map(|c| self.cell(i, c)).unwrap_or("");
        match role {
            First | Last if m.full.is_some() => {
                let (f, l) = clean::split_full(get(Full));
                if role == First { f } else { l }
            }
            Full if m.full.is_none() => format!("{} {}", get(First), get(Last)).trim().into(),
            r => get(r).into(),
        }
    }

    fn canon(role: Role, v: &str) -> String {
        match role {
            Email => clean::email(v),
            Phone => clean::phone(v),
            Address => clean::address(v),
            _ => None,
        }
        .unwrap_or_else(|| fold(v))
    }

    pub fn load_native(&mut self, name: &str, text: &str) -> Res<()> {
        self.tables.push(parse(name, text)?);
        Ok(())
    }

    pub fn run_native(&mut self, maps: Vec<Mapping>, opt: Options) -> Res<model::Outcome> {
        if maps.len() != self.tables.len() {
            return Err("One column mapping is needed for each list.".into());
        }
        for (t, m) in self.tables.iter_mut().zip(maps) {
            if ROLES.iter().any(|r| m.col(*r).is_some_and(|c| c >= t.headers.len())) {
                return Err(format!("A chosen column doesn’t exist in {}.", t.name));
            }
            if m.full.is_none() && m.last.is_none() && m.email.is_none() {
                return Err(format!("Choose a name or email column for {}.", t.name));
            }
            t.map = m;
        }
        self.rows = self.tables.iter().enumerate().flat_map(|(t, x)| (0..x.rows.len()).map(move |r| (t, r))).collect();
        let recs = (0..self.rows.len())
            .map(|i| Rec {
                name: clean::name(&self.role_value(i, First), &self.role_value(i, Last)),
                email: clean::email(&self.role_value(i, Email)),
                phone: clean::phone(&self.role_value(i, Phone)),
                address: clean::address(&self.role_value(i, Address)),
            })
            .collect();
        let mut out = model::find_pairs(recs, opt);
        self.pairs = std::mem::take(&mut out.pairs);
        out.pairs = self.pairs.clone();
        self.ids = (0..self.rows.len()).collect();
        Ok(out)
    }

    /// `decisions`: pair index to "same person?".
    pub fn finish_native(&mut self, decisions: &HashMap<usize, bool>) -> serde_json::Value {
        let (mut same, mut auto, mut never) = (vec![], vec![], vec![]);
        for (i, p) in self.pairs.iter().enumerate() {
            let e = (p.a, p.b);
            match (decisions.get(&i), p.bucket) {
                (Some(true), _) => same.push(e),
                (Some(false), _) | (None, Bucket::Household) => never.push(e),
                (None, Bucket::Merge) => auto.push(e),
                (None, Bucket::Review) => {}
            }
        }
        let (ids, refused) = model::cluster(self.rows.len(), &same, &auto, &never);
        // Number people in the order they first appear.
        let mut order = HashMap::new();
        self.ids = ids.iter().map(|c| { let k = order.len(); *order.entry(*c).or_insert(k) }).collect();
        let houses: HashSet<usize> = self.households().into_values().collect();
        json!({ "rows": self.rows.len(), "people": order.len(), "households": houses.len(), "refused": refused })
    }

    /// person to household number, for people who share a home with someone else in the lists
    fn households(&self) -> BTreeMap<usize, usize> {
        let n = self.ids.iter().max().map_or(0, |m| m + 1);
        let links: Vec<_> = self.pairs.iter().filter(|p| p.bucket == Bucket::Household).map(|p| (self.ids[p.a], self.ids[p.b])).filter(|(a, b)| a != b).collect();
        let (h, _) = model::cluster(n, &links, &[], &[]);
        let mut size: HashMap<usize, usize> = HashMap::new();
        h.iter().for_each(|x| *size.entry(*x).or_default() += 1);
        let mut num = HashMap::new();
        h.iter().enumerate().filter(|(_, x)| size[x] > 1).map(|(p, x)| { let k = num.len() + 1; (p, *num.entry(*x).or_insert(k)) }).collect()
    }

    /// Output columns: the first list's columns, then whatever only the second list has.
    fn plan(&self) -> Vec<(String, Src)> {
        let k = self.tables.len();
        let mut out: Vec<(String, Src)> = vec![];
        for (t, tab) in self.tables.iter().enumerate() {
            for (c, h) in tab.headers.iter().enumerate() {
                if let Some(role) = tab.map.role(c) {
                    let has = |r: Role| out.iter().any(|(_, s)| matches!(s, Src::Role(x) if *x == r));
                    let covered = has(role) || (role == Full && has(First) && has(Last)) || (matches!(role, First | Last) && has(Full));
                    if !covered {
                        out.push((h.clone(), Src::Role(role)));
                    }
                } else {
                    let key = fold(h);
                    let hit = out.iter_mut().find_map(|(n, s)| match s {
                        Src::Named(v) if t > 0 && v[t].is_none() && fold(n) == key => Some(v),
                        _ => None,
                    });
                    match hit {
                        Some(v) => v[t] = Some(c),
                        None => {
                            let mut v = vec![None; k];
                            v[t] = Some(c);
                            out.push((h.clone(), Src::Named(v)));
                        }
                    }
                }
            }
        }
        let mut used = HashSet::new();
        for (h, _) in out.iter_mut() {
            let base = h.clone();
            let mut n = 2;
            while !used.insert(h.to_lowercase()) {
                *h = format!("{base} ({n})");
                n += 1;
            }
        }
        out
    }

    fn value(&self, i: usize, s: &Src) -> String {
        match s {
            Src::Role(r) => self.role_value(i, *r),
            Src::Named(v) => v[self.rows[i].0].map(|c| self.cell(i, c).to_string()).unwrap_or_default(),
        }
    }

    fn write(rows: Vec<Vec<String>>) -> String {
        let mut w = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(vec![]);
        for r in rows {
            w.write_record(&r).expect("writing to memory");
        }
        // The BOM makes Excel read accents correctly.
        format!("\u{feff}{}", String::from_utf8(w.into_inner().expect("writing to memory")).expect("input was UTF-8"))
    }

    fn list_name(&self, t: usize) -> String {
        self.tables[t].name.clone()
    }
}

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Session {
        Session::default()
    }

    /// Adds a list. Returns its headers, a few sample rows and guessed columns.
    pub fn load(&mut self, name: &str, text: &str) -> Result<String, JsError> {
        self.load_native(name, text).map_err(|e| JsError::new(&e))?;
        let t = self.tables.last().unwrap();
        let samples: Vec<String> = (0..t.headers.len()).map(|c| t.rows.iter().map(|r| r[c].as_str()).find(|v| !v.is_empty()).unwrap_or("").chars().take(60).collect()).collect();
        Ok(json!({ "headers": t.headers, "samples": samples, "rows": t.rows.len(), "map": t.map }).to_string())
    }

    /// Finds matches. `maps` is a JSON array with one mapping per list.
    pub fn run(&mut self, maps: &str) -> Result<String, JsError> {
        let maps: Vec<Mapping> = serde_json::from_str(maps)?;
        let o = self.run_native(maps, Options::default()).map_err(|e| JsError::new(&e))?;
        let pairs: Vec<_> = o.pairs.iter().map(|p| json!([p.a, p.b, (p.p * 1e4).round() / 1e4, p.bucket as u8, p.levels])).collect();
        Ok(json!({ "pairs": pairs, "notices": o.notices, "compared": o.compared, "rows": self.rows.len() }).to_string())
    }

    /// One row as shown on a review card.
    pub fn record(&self, i: usize) -> String {
        let (t, r) = self.rows[i];
        json!({ "list": self.list_name(t), "t": t, "line": self.tables[t].lines[r],
            "v": [self.role_value(i, First), self.role_value(i, Last), self.role_value(i, Email), self.role_value(i, Phone), self.role_value(i, Address)] })
        .to_string()
    }

    /// `decisions` is JSON: {"pair index": true if same person}.
    pub fn finish(&mut self, decisions: &str) -> Result<String, JsError> {
        let d: HashMap<usize, bool> = serde_json::from_str(decisions)?;
        Ok(self.finish_native(&d).to_string())
    }

    /// One row per person. Where rows disagree the first list wins and the rest goes in "Other values".
    pub fn export_clean(&self) -> String {
        let plan = self.plan();
        let homes = self.households();
        let n = self.ids.iter().max().map_or(0, |m| m + 1);
        let mut groups: Vec<Vec<usize>> = vec![vec![]; n];
        self.ids.iter().enumerate().for_each(|(i, p)| groups[*p].push(i));
        let mut rows = vec![plan.iter().map(|(h, _)| h.clone()).chain(["Other values", "Person number", "Household number", "Rows combined", "Found in"].map(String::from)).collect::<Vec<_>>()];
        for (p, g) in groups.iter_mut().enumerate() {
            let filled = |i: &usize| plan.iter().filter(|(_, s)| !self.value(*i, s).is_empty()).count();
            g.sort_by_cached_key(|i| (self.rows[*i].0, usize::MAX - filled(i), *i));
            let mut row = vec![];
            let mut other = vec![];
            for (h, s) in &plan {
                let key = |v: &str| if let Src::Role(r) = s { Self::canon(*r, v) } else { fold(v) };
                let mut kept = String::new();
                let mut seen = HashSet::new();
                for &i in g.iter() {
                    let v = self.value(i, s);
                    if v.is_empty() || !seen.insert(key(&v)) {
                        continue;
                    }
                    if kept.is_empty() {
                        kept = v;
                    } else {
                        other.push(format!("{h}: {v}"));
                    }
                }
                row.push(kept);
            }
            let mut lists: Vec<usize> = g.iter().map(|i| self.rows[*i].0).collect();
            lists.dedup();
            row.push(other.join(" | "));
            row.push((p + 1).to_string());
            row.push(homes.get(&p).map(|h| h.to_string()).unwrap_or_default());
            row.push(g.len().to_string());
            row.push(lists.iter().map(|t| self.list_name(*t)).collect::<Vec<_>>().join(" + "));
            rows.push(row);
        }
        Self::write(rows)
    }

    /// Every original row, unchanged, with the person it was assigned to.
    pub fn export_audit(&self) -> String {
        let plan = self.plan();
        let mut rows = vec![["Person number", "List", "Line in file"].map(String::from).into_iter().chain(plan.iter().map(|(h, _)| h.clone())).collect::<Vec<_>>()];
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        order.sort_by_key(|i| (self.ids[*i], *i));
        for i in order {
            let (t, r) = self.rows[i];
            let mut row = vec![(self.ids[i] + 1).to_string(), self.list_name(t), self.tables[t].lines[r].to_string()];
            row.extend(plan.iter().map(|(_, s)| self.value(i, s)));
            rows.push(row);
        }
        Self::write(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(a: &str, b: &str) -> (Session, model::Outcome) {
        let mut s = Session::new();
        s.load_native("A", a).unwrap();
        s.load_native("B", b).unwrap();
        let maps = s.tables.iter().map(|t| t.map.clone()).collect();
        let o = s.run_native(maps, Options::default()).unwrap();
        (s, o)
    }
    const PAD: &str = "Ana,Reyes,ana@x.org,8085550001,1 Pine St\nWei,Chen,wei@x.org,8085550002,2 Lake Rd\nOmar,Haddad,omar@x.org,8085550003,3 Hill Rd\nKai,Akana,kai@x.org,8085550004,4 Beach Rd\nMalia,Silva,malia@x.org,8085550005,5 Church St\n";
    const H: &str = "First,Last,Email,Phone,Address\n";

    #[test]
    fn nickname_and_format_differences_merge() {
        let (mut s, o) = go(&format!("{H}{PAD}Robert,Kealoha,bob@x.org,(808) 555-0199,12 Oak Street\n"), "Full Name;E-mail;Mobile;Street;Shift\nBob KEALOHA;BOB@x.org;808.555.0199;12 oak st;Sat\n");
        assert_eq!(o.pairs.len(), 1);
        assert_eq!(o.pairs[0].bucket, Bucket::Merge);
        s.finish_native(&HashMap::new());
        let out = s.export_clean();
        assert!(out.contains("Robert,Kealoha,bob@x.org,(808) 555-0199,12 Oak Street,Sat"), "{out}");
        assert!(out.contains("First: Bob"), "{out}");
        assert_eq!(s.export_audit().lines().count(), 8);
    }

    #[test]
    fn spouses_and_jr_sr_are_households() {
        let (mut s, o) = go(&format!("{H}{PAD}Robert,Kealoha,,8085550199,12 Oak St\nJohn,Lee Sr.,,8085550111,9 Elm St\n"), &format!("{H}Susan,Kealoha,,8085550199,12 Oak St\nJohn,Lee Jr,,8085550111,9 Elm St\n"));
        assert_eq!(o.pairs.len(), 2);
        assert!(o.pairs.iter().all(|p| p.bucket == Bucket::Household));
        let f = s.finish_native(&HashMap::new());
        assert_eq!((f["people"].as_u64(), f["households"].as_u64()), (Some(9), Some(2)));
    }

    #[test]
    fn couple_rows_need_review() {
        let (_, o) = go(&format!("{H}{PAD}Bob & Sue,Kealoha,k@x.org,8085550199,12 Oak St\n"), &format!("{H}Bob,Kealoha,k@x.org,8085550199,12 Oak St\n"));
        assert_eq!(o.pairs[0].bucket, Bucket::Review);
    }

    #[test]
    fn a_no_is_never_overridden() {
        // 0-1 and 1-2 merge automatically, but someone said 0 and 2 differ.
        let (id, refused) = model::cluster(3, &[], &[(0, 1), (1, 2)], &[(0, 2)]);
        assert_eq!((id[0] == id[1], id[1] == id[2], refused), (true, false, 1));
    }

    #[test]
    fn placeholder_phone_is_ignored() {
        let mut a = String::from(H);
        for i in 0..30 {
            a += &format!("P{i},Q{i},,808-555-1212,\n");
        }
        let (_, o) = go(&a, &format!("{H}{PAD}"));
        assert!(o.pairs.is_empty() && o.notices.len() == 1);
    }

    #[test]
    fn odd_files() {
        assert!(parse("x", "").is_err() && parse("x", "Name,Email\n").is_err());
        let t = parse("x", "\u{feff}Name\tName\t\nA\tB\n\n\"multi\nline\"\tC\tD\textra\n").unwrap();
        assert_eq!(t.headers, ["Name", "Name (2)", "Column 3", "Column 4"]);
        assert_eq!((t.rows.len(), t.rows[1][0].as_str()), (2, "multi\nline"));
        for text in ["Name\nA\nB\n", "Name\r\nA\r\nB\r\n"] {
            assert_eq!(parse("x", text).unwrap().lines, [2, 3]);
        }
    }

    #[test]
    fn guesses_skip_lookalike_headers() {
        let h = ["Last Donation", "First Name", "Last Name", "Email Opt-in", "Email", "Address 2", "Address"].map(String::from);
        let m = guess(&h);
        assert_eq!((m.first, m.last, m.email, m.address), (Some(1), Some(2), Some(4), Some(6)));
    }
}
