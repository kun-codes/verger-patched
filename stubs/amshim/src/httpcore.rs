pub fn parse_url(url: &str) -> Option<(bool, String, u16, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let https = match scheme.to_ascii_lowercase().as_str() { "https" => true, "http" => false, _ => return None };
    let rest = rest.split('#').next().unwrap_or("");
    let cut = rest.find(['/', '?']).unwrap_or(rest.len());
    let (auth, path) = rest.split_at(cut);
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    let default = if https { 443 } else { 80 };
    let (host, port) = if let Some(v6) = auth.strip_prefix('[') {
        let (h, p) = v6.split_once(']')?;
        (h, match p.strip_prefix(':') { Some(p) => p.parse().ok()?, None => default })
    } else {
        match auth.rsplit_once(':') { Some((h, p)) => (h, p.parse().ok()?), None => (auth, default) }
    };
    if host.is_empty() { return None; }
    let path = if path.is_empty() { "/".to_string() } else if path.starts_with('?') { format!("/{path}") } else { path.to_string() };
    Some((https, host.to_string(), port, path))
}

pub fn parse_raw_headers(raw: &str) -> (String, u16, String, Vec<(String, String)>) {
    let mut lines = raw.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.splitn(3, ' ');
    let version = parts.next().unwrap_or("").trim_start_matches("HTTP/").to_string();
    let status = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let reason = parts.next().unwrap_or("").to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    for l in lines.filter(|l| !l.is_empty()) {
        if let Some((n, v)) = l.split_once(':') { append(&mut headers, n.trim(), v.trim()); }
    }
    (version, status, reason, headers)
}

pub fn is_content_header(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(),
        "content-type" | "content-length" | "content-encoding" | "content-language" | "content-location"
        | "content-md5" | "content-range" | "content-disposition" | "expires" | "last-modified")
}

pub fn get<'a>(list: &'a [(String, String)], name: &str) -> Option<&'a str> {
    list.iter().find(|e| e.0.eq_ignore_ascii_case(name)).map(|e| e.1.as_str())
}
pub fn set(list: &mut Vec<(String, String)>, name: &str, value: &str) -> bool {
    match list.iter_mut().find(|e| e.0.eq_ignore_ascii_case(name)) {
        Some(e) => { e.1 = value.to_string(); true }
        None => { list.push((name.to_string(), value.to_string())); false }
    }
}
pub fn append(list: &mut Vec<(String, String)>, name: &str, value: &str) {
    match list.iter_mut().find(|e| e.0.eq_ignore_ascii_case(name)) {
        Some(e) => { e.1.push_str(", "); e.1.push_str(value); }
        None => list.push((name.to_string(), value.to_string())),
    }
}
pub fn remove(list: &mut Vec<(String, String)>, name: &str) -> bool {
    let n = list.len();
    list.retain(|e| !e.0.eq_ignore_ascii_case(name));
    list.len() != n
}

pub fn parse_media(s: &str) -> (String, String) {
    let mut it = s.split(';');
    let media = it.next().unwrap_or("").trim().to_string();
    let charset = it.filter_map(|p| p.split_once('=')).find(|(k, _)| k.trim().eq_ignore_ascii_case("charset"))
        .map(|(_, v)| v.trim().trim_matches('"').to_string()).unwrap_or_default();
    (media, charset)
}
pub fn format_media(media: &str, charset: &str) -> String {
    if charset.is_empty() { media.to_string() } else { format!("{media}; charset={charset}") }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cookie { pub name: String, pub value: String, pub domain: String, pub path: String }

pub fn cookie_header(jar: &[Cookie], host: &str, path: &str) -> Option<String> {
    let host = host.to_ascii_lowercase();
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let v: Vec<String> = jar.iter().filter(|c| {
        let d = c.domain.trim_start_matches('.').to_ascii_lowercase();
        let p = if c.path.is_empty() { "/" } else { c.path.as_str() };
        !d.is_empty() && (host == d || host.ends_with(&format!(".{d}")))
            && (path == p || path.starts_with(p) && (p.ends_with('/') || path[p.len()..].starts_with('/')))
    }).map(|c| format!("{}={}", c.name, c.value)).collect();
    if v.is_empty() { None } else { Some(v.join("; ")) }
}

pub struct Body { st: std::sync::Mutex<BodySt>, cv: std::sync::Condvar }
struct BodySt { data: Vec<u8>, done: bool, err: i32 }
impl Body {
    pub fn new() -> Body { Body { st: std::sync::Mutex::new(BodySt { data: Vec::new(), done: false, err: 0 }), cv: std::sync::Condvar::new() } }
    pub fn full(data: Vec<u8>) -> Body { let b = Body::new(); b.st.lock().unwrap().data = data; b.finish(0); b }
    pub fn push(&self, chunk: &[u8]) { self.st.lock().unwrap().data.extend_from_slice(chunk); self.cv.notify_all(); }
    pub fn finish(&self, err: i32) { let mut s = self.st.lock().unwrap(); s.done = true; s.err = err; self.cv.notify_all(); }
    pub fn is_done(&self) -> bool { self.st.lock().unwrap().done }
    pub fn len(&self) -> usize { self.st.lock().unwrap().data.len() }
    pub fn read_at(&self, pos: usize, max: usize) -> Result<Vec<u8>, i32> {
        let mut s = self.st.lock().unwrap();
        while s.data.len() <= pos && !s.done { s = self.cv.wait(s).unwrap(); }
        if s.data.len() <= pos && s.err < 0 { return Err(s.err); }
        let end = s.data.len().min(pos.saturating_add(max));
        Ok(s.data.get(pos..end).unwrap_or(&[]).to_vec())
    }
    pub fn all(&self) -> Result<Vec<u8>, i32> {
        let mut s = self.st.lock().unwrap();
        while !s.done { s = self.cv.wait(s).unwrap(); }
        if s.err < 0 { Err(s.err) } else { Ok(s.data.clone()) }
    }
}

pub fn parse_content_range(v: &str) -> Option<(String, Option<(u64, u64)>, Option<u64>)> {
    let (unit, rest) = v.trim().split_once(' ')?;
    let (range, len) = rest.trim().split_once('/')?;
    let len = if len.trim() == "*" { None } else { Some(len.trim().parse().ok()?) };
    let range = if range.trim() == "*" { None } else {
        let (a, b) = range.trim().split_once('-')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    Some((unit.to_string(), range, len))
}

/// What is missing when a body broke off after `got` bytes, as positions in the whole file: (first, last, size of the file).
pub fn missing_part(status: u16, headers: &[(String, String)], got: u64) -> Option<(u64, u64, u64)> {
    if get(headers, "Content-Encoding").is_some() { return None; }
    let len: u64 = get(headers, "Content-Length")?.parse().ok()?;
    let (first, size) = match status {
        200 => (0, len),
        206 => { let (_, r, size) = parse_content_range(get(headers, "Content-Range")?)?; (r?.0, size?) }
        _ => return None,
    };
    if got < len { Some((first + got, first + len - 1, size)) } else { None }
}

/// What the last big download measured: bits per second, and when (seconds since 1970). Written as "<bits> <time>".
pub fn parse_speed(text: &str, now: u64) -> Option<u64> {
    let (bits, at) = text.trim().split_once(' ')?;
    let (bits, at): (u64, u64) = (bits.parse().ok()?, at.parse().ok()?);
    if at <= now && now - at < 7 * 86400 { Some(bits) } else { None }
}

/// The player starts the first song with the first stream of the list, which is lossy, because it has measured nothing yet.
/// With a connection measured at ten times what the best lossless stream needs (its first ten seconds are there in one), this
/// puts the lossless streams first, the best one at the top. None: leave the list alone. The length stays the same.
pub fn lossless_first(list: &str, speed: u64) -> Option<String> {
    if !list.starts_with("#EXTM3U") { return None; }
    let mut lines: Vec<&str> = list.split('\n').collect();
    let at: Vec<usize> = (0..lines.len().saturating_sub(1)).filter(|&i| lines[i].starts_with("#EXT-X-STREAM-INF:")).collect();
    if at.iter().any(|&i| lines[i + 1].starts_with('#') || lines[i + 1].trim().is_empty()) { return None; }
    let field = |l: &str, name: &str| l.split([':', ',']).find_map(|f| f.strip_prefix(name)).map(|v| v.trim().trim_matches('"').to_string());
    // (0, minus the bandwidth) for a lossless stream, (1, 0) for the others, which keep their order
    let rank = |i: usize| if field(lines[i], "CODECS=").is_some_and(|c| c == "alac" || c == "qlac") {
        field(lines[i], "BANDWIDTH=").and_then(|b| b.parse::<i64>().ok()).map(|b| (0, -b))
    } else { Some((1, 0)) };
    let mut order = at.iter().map(|&i| Some((rank(i)?, i))).collect::<Option<Vec<_>>>()?;
    order.sort_by_key(|e| e.0);
    let best = match order.first() { Some(((0, b), _)) => b.unsigned_abs(), _ => return None };
    if speed / 10 < best { return None; }
    let moved: Vec<(&str, &str)> = order.iter().map(|e| (lines[e.1], lines[e.1 + 1])).collect();
    for (&i, m) in at.iter().zip(moved) { (lines[i], lines[i + 1]) = m; }
    Some(lines.join("\n"))
}

/// Whether a GET that got no answer is sent again. `took`: this try, `waited`: all tries so far, in ms.
pub fn send_again(hr: i32, tries: u32, took: u64, waited: u64) -> bool {
    match hr as u32 {
        // no connection, or a TLS handshake that stands still
        0x8007_2EE2 | 0x8007_2F7D if took >= 3_000 => waited < 19_000,
        // cut off at once: mostly a kept connection that the server closed at the moment it was used again
        0x8007_2F7D | 0x8007_2F78 | 0x8007_2EFE | 0x8007_2746 | 0x8007_2745 => tries < 2 && took < 3_000,
        _ => false,
    }
}

/// Whether the server can send the rest of a body that breaks off: it says so, or it just did. Others answer from the start again.
pub fn can_go_on(status: u16, headers: &[(String, String)]) -> bool {
    missing_part(status, headers, 0).is_some() && (status == 206 || get(headers, "Accept-Ranges").is_some_and(|v| v.trim().eq_ignore_ascii_case("bytes")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn can_go_on() {
        let h = |l: &[(&str, &str)]| l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        assert!(super::can_go_on(200, &h(&[("Content-Length", "10"), ("Accept-Ranges", "bytes")])));
        assert!(super::can_go_on(206, &h(&[("Content-Length", "10"), ("Content-Range", "bytes 0-9/20")])));
        assert!(!super::can_go_on(200, &h(&[("Content-Length", "10")])));
        assert!(!super::can_go_on(200, &h(&[("Content-Length", "10"), ("Accept-Ranges", "none")])));
        assert!(!super::can_go_on(200, &h(&[("Content-Length", "10"), ("Accept-Ranges", "bytes"), ("Content-Encoding", "gzip")])));
    }
    #[test]
    fn speed_kept_with_its_age() {
        assert_eq!(super::parse_speed("90000000 1000\n", 1000 + 86400), Some(90_000_000));
        assert_eq!(super::parse_speed("90000000 1000", 1000 + 7 * 86400), None);   // too old
        assert_eq!(super::parse_speed("90000000 2000", 1000), None);               // the clock was changed
        assert_eq!(super::parse_speed("", 1000), None);
        assert_eq!(super::parse_speed("x y", 1000), None);
    }
    #[test]
    fn lossless_first_only_on_a_fast_line() {
        let v = |bw: u32, c: &str, n: &str| format!("#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=1,BANDWIDTH={bw},CODECS=\"{c}\",AUDIO=\"{n}\"\n{n}.m3u8\n");
        let (aac, low, high) = (v(270_000, "mp4a.40.2", "aac"), v(1_072_000, "alac", "cd"), v(9_000_000, "alac", "hires"));
        let head = "#EXTM3U\n#EXT-X-SESSION-KEY:METHOD=X,URI=\"k\"\n";
        let list = format!("{head}{aac}{low}#EXT-X-SESSION-DATA:DATA-ID=\"d\"\n{high}");
        let want = format!("{head}{high}{low}#EXT-X-SESSION-DATA:DATA-ID=\"d\"\n{aac}");
        assert_eq!(super::lossless_first(&list, 90_000_000).as_deref(), Some(want.as_str()));
        assert_eq!(want.len(), list.len());
        assert_eq!(super::lossless_first(&list, 89_999_990), None);                           // not fast enough for the best one
        assert_eq!(super::lossless_first(&format!("{head}{aac}"), 90_000_000), None);         // nothing lossless
        assert_eq!(super::lossless_first("#EXTM3U\n#EXTINF:6,\na.m4s\n", 90_000_000), None);  // the list of one stream
        assert_eq!(super::lossless_first(&list.replace("cd.m3u8", "#x"), 90_000_000), None);  // not the form it knows
        assert_eq!(super::lossless_first("{}", 90_000_000), None);
        let crlf = list.trim_end().replace('\n', "\r\n");
        assert_eq!(super::lossless_first(&crlf, 90_000_000).unwrap().len(), crlf.len());
    }
    #[test]
    fn send_again() {
        let f = |hr: u32, tries, took, waited| super::send_again(hr as i32, tries, took, waited);
        assert!(f(0x8007_2EE2, 1, 4_000, 4_000) && f(0x8007_2EE2, 4, 4_000, 16_100), "no connection: until the old limit of 20 s");
        assert!(!f(0x8007_2EE2, 5, 4_000, 20_100) && !f(0x8007_2F7D, 2, 15_000, 21_000));
        assert!(f(0x8007_2F78, 1, 2, 2) && !f(0x8007_2F78, 2, 2, 4), "cut off: once more");
        assert!(f(0x8007_2F7D, 1, 6_000, 6_000) && f(0x8007_2F7D, 1, 50, 50) && !f(0x8007_2F7D, 2, 50, 100), "a server that refuses TLS is not asked again and again");
        assert!(!f(0x8007_274C, 1, 21_000, 21_000), "the response was waited for long enough");
        assert!(!f(0x8007_2F8F, 1, 5, 5) && !f(0x8007_2EFD, 1, 5, 5) && !f(0x8007_2EE7, 1, 5, 5), "bad certificate, refused, no such name: as before");
    }
    #[test]
    fn cookie_matching() {
        let c = |n: &str, d: &str, p: &str| super::Cookie { name: n.into(), value: "v".into(), domain: d.into(), path: p.into() };
        let jar = [c("a", ".apple.com", "/"), c("b", "itsliveradio.apple.com", "/gl"), c("x", "other.com", "/")];
        assert_eq!(super::cookie_header(&jar, "itsliveradio.apple.com", "/gl/1/index.m3u8?x=1").as_deref(), Some("a=v; b=v"));
        assert_eq!(super::cookie_header(&jar, "ITSLIVERADIO.apple.com", "/glx").as_deref(), Some("a=v"));
        assert_eq!(super::cookie_header(&jar, "notapple.com", "/"), None);
    }

    use super::*;
    #[test]
    fn urls() {
        assert_eq!(parse_url("https://bag.itunes.apple.com/bag.xml?a=1&b=2"), Some((true, "bag.itunes.apple.com".into(), 443, "/bag.xml?a=1&b=2".into())));
        assert_eq!(parse_url("http://h:8080"), Some((false, "h".into(), 8080, "/".into())));
        assert_eq!(parse_url("http://u:p@h/x#frag"), Some((false, "h".into(), 80, "/x".into())));
        assert_eq!(parse_url("https://h?q"), Some((true, "h".into(), 443, "/?q".into())));
        assert_eq!(parse_url("https://[::1]:444/p"), Some((true, "::1".into(), 444, "/p".into())));
        assert_eq!(parse_url("ftp://h/"), None);
    }
    #[test]
    fn raw_headers() {
        let (v, s, r, h) = parse_raw_headers("HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nSet-Cookie: a=1\r\nset-cookie: b=2\r\n\r\n");
        assert_eq!((v.as_str(), s, r.as_str()), ("1.1", 404, "Not Found"));
        assert_eq!(get(&h, "content-type"), Some("text/plain"));
        assert_eq!(get(&h, "Set-Cookie"), Some("a=1, b=2"));
        assert!(is_content_header("Content-Length") && !is_content_header("Set-Cookie"));
    }
    #[test]
    fn lists_and_media() {
        let mut l = Vec::new();
        assert!(!set(&mut l, "A", "1"));
        assert!(set(&mut l, "a", "2"));
        assert_eq!(get(&l, "A"), Some("2"));
        assert!(remove(&mut l, "A") && l.is_empty());
        assert_eq!(parse_media("application/json; Charset=\"UTF-8\""), ("application/json".into(), "UTF-8".into()));
        assert_eq!(format_media("text/plain", ""), "text/plain");
    }

    #[test]
    fn body_streams_and_waits() {
        let b = std::sync::Arc::new(Body::new());
        let w = b.clone();
        let t = std::thread::spawn(move || { w.push(b"abc"); std::thread::sleep(std::time::Duration::from_millis(20)); w.push(b"de"); w.finish(0); });
        assert_eq!(b.read_at(0, 2).unwrap(), b"ab");
        assert_eq!(b.all().unwrap(), b"abcde");
        assert_eq!(b.read_at(3, 10).unwrap(), b"de");
        assert!(b.read_at(5, 10).unwrap().is_empty());
        t.join().unwrap();
        let e = Body::new(); e.push(b"x"); e.finish(-5);
        assert_eq!(e.read_at(0, 9).unwrap(), b"x");
        assert_eq!(e.read_at(1, 9), Err(-5));
        assert_eq!(e.all(), Err(-5));
        assert_eq!(Body::full(b"q".to_vec()).all().unwrap(), b"q");
    }
    #[test]
    fn broken_off() {
        let h = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let part = h(&[("content-length", "1000"), ("Content-Range", "bytes 500-1499/9000")]);
        assert_eq!(missing_part(206, &part, 0), Some((500, 1499, 9000)));
        assert_eq!(missing_part(206, &part, 300), Some((800, 1499, 9000)));
        assert_eq!(missing_part(206, &part, 1000), None);
        assert_eq!(missing_part(200, &h(&[("Content-Length", "10")]), 4), Some((4, 9, 10)));
        assert_eq!(missing_part(200, &h(&[("Content-Length", "10"), ("Content-Encoding", "gzip")]), 4), None);
        assert_eq!(missing_part(206, &h(&[("Content-Length", "10")]), 4), None);
        assert_eq!(missing_part(200, &h(&[]), 4), None);
        assert_eq!(missing_part(404, &h(&[("Content-Length", "10")]), 4), None);
    }
    #[test]
    fn content_range() {
        assert_eq!(super::parse_content_range("bytes 0-1090/6173803"), Some(("bytes".into(), Some((0, 1090)), Some(6173803))));
        assert_eq!(super::parse_content_range("bytes */123"), Some(("bytes".into(), None, Some(123))));
        assert_eq!(super::parse_content_range("bytes 5-9/*"), Some(("bytes".into(), Some((5, 9)), None)));
        assert_eq!(super::parse_content_range("garbage"), None);
    }
}
