pub type Entry = (String, String, u32, String);

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r") }
fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' { out.push(c); continue; }
        match it.next() { Some('t') => out.push('\t'), Some('n') => out.push('\n'), Some('r') => out.push('\r'), Some(o) => out.push(o), None => {} }
    }
    out
}

pub fn format(entries: &[Entry]) -> String {
    entries.iter().map(|(c, k, t, v)| format!("{}\t{}\t{t}\t{}\n", esc(c), esc(k), esc(v))).collect()
}

pub fn parse(text: &str) -> Vec<Entry> {
    text.lines().filter_map(|l| {
        let mut f = l.split('\t');
        let (c, k, t, v) = (f.next()?, f.next()?, f.next()?.parse().ok()?, f.next()?);
        if f.next().is_some() { return None; }
        Some((unesc(c), unesc(k), t, unesc(v)))
    }).collect()
}

// The app stores its window's state and place, also while the window is minimised: state 2 and the place -32000, -32000,
// which is where Windows keeps minimised windows. Ended in that state (a crash, "Force quit"), the next start opened
// minimised: nothing appeared on the screen. Such a stored state is read as "normal", and its place is left to the app.
// (Whether the window was maximised before it was minimised is not stored: it comes back in its normal size.)
pub fn shown(entries: Vec<Entry>) -> Vec<Entry> {
    let hidden = |v: &str| v.parse::<i64>().map_or(false, |n| n <= -30000);
    entries.into_iter().filter_map(|(c, k, t, v)| match k.as_str() {
        "InitialWindowState" if v == "2" => Some((c, k, t, "0".to_string())),
        "InitialWindowPositionX" | "InitialWindowPositionY" if hidden(&v) => None,
        _ => Some((c, k, t, v)),
    }).collect()
}

pub fn child_names(entries: &[Entry], path: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for e in entries {
        if let Some(rest) = e.0.strip_prefix(path).and_then(|r| r.strip_prefix('/')) {
            let n = rest.split('/').next().unwrap_or("");
            if !n.is_empty() && !v.iter().any(|x| x.eq_ignore_ascii_case(n)) { v.push(n.to_string()); }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn children() {
        let e = |p: &str| (p.to_string(), "k".to_string(), 11u32, "1".to_string());
        let es = [e("L"), e("L/a"), e("L/a/x"), e("L/b"), e("La/z"), e("R/c")];
        assert_eq!(super::child_names(&es, "L"), ["a", "b"]);
        assert_eq!(super::child_names(&es, "L/a"), ["x"]);
    }
    #[test]
    fn minimised_state_is_not_restored() {
        let e = |k: &str, t: u32, v: &str| ("L".to_string(), k.to_string(), t, v.to_string());
        let stored = vec![e("InitialWindowHeight", 8, "576"), e("InitialWindowPositionX", 8, "-32000"), e("InitialWindowPositionY", 8, "-32000"),
                          e("InitialWindowState", 4, "2"), e("InitialWindowWidth", 8, "1080"), e("Volume", 4, "2")];
        assert_eq!(super::shown(stored), vec![e("InitialWindowHeight", 8, "576"), e("InitialWindowState", 4, "0"), e("InitialWindowWidth", 8, "1080"), e("Volume", 4, "2")]);
        // a maximised or normal window, also one left of the first monitor, stays as stored
        let kept = vec![e("InitialWindowPositionX", 8, "-1920"), e("InitialWindowPositionY", 8, "0"), e("InitialWindowState", 4, "1")];
        assert_eq!(super::shown(kept.clone()), kept);
    }
    #[test]
    fn round_trip() {
        let e = vec![("L".to_string(), "LicenseAccepted".to_string(), 11, "1".to_string()),
                     ("L/a\tb".to_string(), "k\\x".to_string(), 12, "line1\nline2".to_string())];
        assert_eq!(super::parse(&super::format(&e)), e);
        assert_eq!(super::parse("garbage\nL\tk\tnot-a-number\tv\nL\tk\t4\t42\n"), vec![("L".into(), "k".into(), 4, "42".into())]);
    }
}
