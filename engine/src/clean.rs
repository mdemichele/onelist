//! Turns messy cells into comparable values.
use std::collections::HashMap;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Lowercase, strip accents, okina and apostrophes, turn other punctuation into spaces.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.nfkd() {
        if is_combining_mark(c) || matches!(c, '\'' | '’' | '‘' | 'ʻ' | 'ʼ' | '`' | '.') {
            continue;
        }
        if c.is_alphanumeric() || c == '&' {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.truncate(out.trim_end().len());
    out
}

pub fn email(s: &str) -> Option<String> {
    let t: String = s.trim().trim_start_matches("mailto:").to_lowercase();
    let at = t.find('@')?;
    (at > 0 && t[at..].contains('.') && !t.contains(char::is_whitespace)).then_some(t)
}

pub fn phone(s: &str) -> Option<String> {
    let lower = s.to_lowercase();
    let main = lower.split(['x', 'e']).next().unwrap_or(""); // drop "x12", "ext 12"
    let d: Vec<char> = main.chars().filter(char::is_ascii_digit).collect();
    if d.len() < 7 || d.iter().all(|c| *c == d[0]) {
        return None;
    }
    Some(d[d.len().saturating_sub(10)..].iter().collect())
}

pub fn address(s: &str) -> Option<String> {
    let f = fold(&s.replace('#', " unit "));
    let words: Vec<&str> = f
        .split(' ')
        .map(|w| match w {
            "street" => "st",
            "avenue" | "av" => "ave",
            "road" => "rd",
            "drive" => "dr",
            "lane" => "ln",
            "place" => "pl",
            "court" => "ct",
            "circle" => "cir",
            "boulevard" => "blvd",
            "highway" => "hwy",
            "parkway" => "pkwy",
            "terrace" => "ter",
            "apartment" | "apt" | "suite" | "ste" => "unit",
            "north" => "n",
            "south" => "s",
            "east" => "e",
            "west" => "w",
            w => w,
        })
        .filter(|w| !w.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Name {
    pub first: Option<String>,
    pub last: Option<String>,
    pub suffix: Option<String>,
    /// "Bob & Sue": one row standing for two people.
    pub couple: bool,
}

fn take_suffix(words: &mut Vec<String>) -> Option<String> {
    if words.len() < 2 {
        return None;
    }
    let s = match words.last()?.as_str() {
        "jr" | "junior" => "jr",
        "sr" | "senior" => "sr",
        "ii" | "2nd" => "ii",
        "iii" | "3rd" => "iii",
        "iv" => "iv",
        _ => return None,
    };
    words.pop();
    Some(s.into())
}

fn split_words(s: &str) -> Vec<String> {
    fold(s).split(' ').filter(|w| !w.is_empty()).map(Into::into).collect()
}

fn before_and(mut w: Vec<String>) -> (Vec<String>, bool) {
    match w.iter().position(|x| x == "&" || x == "and") {
        Some(i) if i > 0 => {
            w.truncate(i);
            (w, true)
        }
        _ => (w, false),
    }
}

pub fn name(first: &str, last: &str) -> Name {
    let (mut f, couple) = before_and(split_words(first));
    let mut l = split_words(last);
    let suffix = take_suffix(&mut l).or_else(|| take_suffix(&mut f));
    let join = |w: Vec<String>| (!w.is_empty()).then(|| w.join(" "));
    Name { first: join(f), last: join(l), suffix, couple }
}

/// Splits one "Full name" cell into raw first and last parts.
pub fn split_full(s: &str) -> (String, String) {
    let s = s.trim();
    if let Some((l, f)) = s.split_once(',') {
        let tail = split_words(f);
        if !(tail.len() == 1 && matches!(tail[0].as_str(), "jr" | "sr" | "ii" | "iii" | "iv")) {
            return (f.trim().into(), l.trim().into());
        }
    }
    let plain = s.replace(',', " ");
    let mut w: Vec<&str> = plain.split_whitespace().collect();
    if w.len() > 2 && matches!(fold(w[0]).as_str(), "mr" | "mrs" | "ms" | "miss" | "dr" | "rev") {
        w.remove(0);
    }
    if w.len() < 2 {
        return (w.join(" "), String::new());
    }
    let suffix = w.len() > 2 && matches!(fold(w[w.len() - 1]).as_str(), "jr" | "sr" | "ii" | "iii" | "iv");
    let mut cut = w.len() - if suffix { 2 } else { 1 };
    // Keep "de la Cruz", "van Dyke" and similar together.
    while cut > 1 && matches!(fold(w[cut - 1]).as_str(), "de" | "la" | "del" | "van" | "von" | "der" | "da" | "dos") {
        cut -= 1;
    }
    (w[..cut].join(" "), w[cut..].join(" "))
}

const NICKNAMES: &str = "james jim jimmy jamie;robert bob bobby rob robbie bert;john jack johnny;michael mike mikey mick;william bill billy will willie liam;david dave davey;richard rick ricky rich dick;joseph joe joey;thomas tom tommy;charles charlie chuck;christopher chris topher;christine chris chrissy tina;christina chris tina;daniel dan danny;matthew matt;anthony tony;steven steve stephen;andrew andy drew;joshua josh;kenneth ken kenny;edward ed eddie ted ned;ronald ron ronnie;timothy tim timmy;jeffrey jeff geoffrey geoff;gary garry;nicholas nick nicky;jonathan jon;lawrence larry laurence;gregory greg gregg;samuel sam sammy;samantha sam;benjamin ben benny;patrick pat paddy;patricia pat patty tricia trish;alexander alex al;alexandra alex sandra lexi;raymond ray;donald don donnie;gerald jerry gerry;peter pete;philip phil phillip;douglas doug;frederick fred freddie;francis frank;leonard leo len lenny;walter walt;zachary zach zack;nathaniel nate nathan;theodore ted theo teddy;albert al bert;elizabeth liz beth betty eliza lizzie betsy libby;jennifer jen jenny;margaret maggie meg peggy marge;katherine kate katie kathy catherine cathy kat kathryn;barbara barb babs;susan sue susie suzanne;deborah deb debbie debra;jessica jess jessie;rebecca becky becca;michelle shelly shell;kimberly kim;cynthia cindy;pamela pam;victoria vicky tori;stephanie steph;amanda mandy;dorothy dot dottie;virginia ginny;judith judy;abigail abby;jacqueline jackie;madeline maddie;melissa missy mel;teresa terry theresa tess;eleanor ellie nell;isabella bella izzy;ann anne annie anna";

pub struct Nicknames(HashMap<&'static str, Vec<u16>>);

impl Nicknames {
    pub fn new() -> Self {
        let mut m: HashMap<&'static str, Vec<u16>> = HashMap::new();
        for (i, g) in NICKNAMES.split(';').enumerate() {
            for n in g.split(' ') {
                m.entry(n).or_default().push(i as u16);
            }
        }
        Self(m)
    }
    pub fn groups(&self, first: &str) -> &[u16] {
        let w = first.split(' ').next().unwrap_or("");
        self.0.get(w).map_or(&[], |v| v)
    }
}

/// Jaro-Winkler, with the usual 0.7 floor before the shared-prefix bonus.
pub fn jaro_winkler(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.is_ascii() && b.is_ascii() && a.len() <= 64 && b.len() <= 64 {
        return jw_ascii(a.as_bytes(), b.as_bytes());
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let win = (a.len().max(b.len()) / 2).saturating_sub(1);
    let mut used = vec![false; b.len()];
    let mut ma = Vec::with_capacity(a.len());
    for (i, c) in a.iter().enumerate() {
        for j in i.saturating_sub(win)..(i + win + 1).min(b.len()) {
            if !used[j] && b[j] == *c {
                used[j] = true;
                ma.push(*c);
                break;
            }
        }
    }
    if ma.is_empty() {
        return 0.0;
    }
    let m = ma.len() as f64;
    let mb = b.iter().zip(&used).filter(|(_, u)| **u).map(|(c, _)| c);
    let t = (ma.iter().zip(mb).filter(|(x, y)| x != y).count() / 2) as f64;
    let j = (m / a.len() as f64 + m / b.len() as f64 + (m - t) / m) / 3.0;
    if j <= 0.7 {
        return j;
    }
    let p = a.iter().zip(&b).take(4).take_while(|(x, y)| x == y).count() as f64;
    j + p * 0.1 * (1.0 - j)
}

/// Same result as above without allocating. Nearly every cell takes this path.
fn jw_ascii(a: &[u8], b: &[u8]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let win = (a.len().max(b.len()) / 2).saturating_sub(1);
    let (mut ua, mut ub) = (0u64, 0u64);
    for (i, c) in a.iter().enumerate() {
        for j in i.saturating_sub(win)..(i + win + 1).min(b.len()) {
            if b[j] == *c && ub >> j & 1 == 0 {
                ub |= 1 << j;
                ua |= 1 << i;
                break;
            }
        }
    }
    if ua == 0 {
        return 0.0;
    }
    let m = ua.count_ones() as f64;
    let mut off = 0;
    while ua != 0 {
        off += (a[ua.trailing_zeros() as usize] != b[ub.trailing_zeros() as usize]) as u32;
        ua &= ua - 1;
        ub &= ub - 1;
    }
    let j = (m / a.len() as f64 + m / b.len() as f64 + (m - (off / 2) as f64) / m) / 3.0;
    if j <= 0.7 {
        return j;
    }
    let p = a.iter().zip(b).take(4).take_while(|(x, y)| x == y).count() as f64;
    j + p * 0.1 * (1.0 - j)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folds_accents_and_okina() {
        assert_eq!(fold("  Kaʻahumanu  "), "kaahumanu");
        assert_eq!(fold("José O'Brien-Núñez"), "jose obrien nunez");
    }
    #[test]
    fn phones() {
        assert_eq!(phone("+1 (808) 555-0142 ext 9").as_deref(), Some("8085550142"));
        assert_eq!(phone("000-000-0000"), None);
        assert_eq!(phone("n/a"), None);
    }
    #[test]
    fn addresses() {
        assert_eq!(address("12 Oak Street, Apt. 4"), address("12 oak st #4"));
    }
    #[test]
    fn names() {
        assert_eq!(split_full("Smith, Jane"), ("Jane".into(), "Smith".into()));
        assert_eq!(split_full("Dr. Ana de la Cruz"), ("Ana".into(), "de la Cruz".into()));
        let (f, l) = split_full("John Smith, Jr.");
        let n = name(&f, &l);
        assert_eq!((n.first.as_deref(), n.last.as_deref(), n.suffix.as_deref()), (Some("john"), Some("smith"), Some("jr")));
        assert!(name("Bob & Sue", "Lee").couple);
    }
    #[test]
    fn nicknames_do_not_chain() {
        let n = Nicknames::new();
        let share = |a, b| n.groups(a).iter().any(|g| n.groups(b).contains(g));
        assert!(share("bob", "robert") && share("pat", "patrick") && share("pat", "patricia"));
        assert!(!share("patrick", "patricia"));
    }
    #[test]
    fn jw_known_value() {
        assert!((jaro_winkler("martha", "marhta") - 0.9611).abs() < 1e-3);
        // Long strings take the general path; both must agree.
        let pad = "x".repeat(60);
        for (a, b) in [("dwayne", "duane"), ("dixon", "dicksonx"), ("abcvwxyz", "cabvwxyz")] {
            let (la, lb) = (format!("{a}é"), format!("{b}é"));
            assert!(jaro_winkler(a, b) > 0.8 && jaro_winkler(&la, &lb) > 0.8);
            assert!(jaro_winkler(&format!("{a}{pad}"), &format!("{b}{pad}")) > 0.9);
        }
    }
}
