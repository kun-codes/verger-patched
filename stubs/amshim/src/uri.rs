pub fn app_uri_path(uri: &str, root: &str) -> Option<String> {
    let lower = uri.to_ascii_lowercase();
    let rest = ["ms-appx:///", "ms-appx-web:///"].iter().find(|p| lower.starts_with(*p)).map(|p| &uri[p.len()..])
        .or_else(|| ["ms-appx://", "ms-appx-web://"].iter().find(|p| lower.starts_with(*p)).and_then(|p| uri[p.len()..].split_once('/').map(|x| x.1)))?;
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    if rest.is_empty() || rest.split('/').any(|c| c == "..") { return None; }
    Some(format!("{root}\\{}", rest.replace('/', "\\")))
}

pub fn pick_language_variant(name: &str, files: &[String], lang: &str) -> Option<String> {
    let (stem, ext) = name.rfind('.').map_or((name, ""), |i| (&name[..i], &name[i..]));
    let prefix = format!("{stem}.language-").to_ascii_lowercase();
    let tagged: Vec<(&String, String)> = files.iter().filter_map(|f| {
        let l = f.to_ascii_lowercase();
        let tag = l.strip_prefix(&prefix)?.strip_suffix(&ext.to_ascii_lowercase())?.to_string();
        Some((f, tag))
    }).collect();
    let lang = lang.to_ascii_lowercase();
    let primary = lang.split('-').next().unwrap_or("").to_string();
    let find = |want: &dyn Fn(&str) -> bool| tagged.iter().find(|(_, t)| want(t)).map(|(f, _)| (*f).clone());
    find(&|t| t == lang)
        .or_else(|| find(&|t| t == primary))
        .or_else(|| find(&|t| t.split('-').next() == Some(primary.as_str())))
        .or_else(|| find(&|t| t == "en-us"))
        .or_else(|| tagged.first().map(|(f, _)| (*f).clone()))
}

pub fn decode_text(b: &[u8], encoding: i32) -> String {
    let utf16 = |b: &[u8], be: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    if let Some(r) = b.strip_prefix(&[0xef, 0xbb, 0xbf]) { return String::from_utf8_lossy(r).into_owned(); }
    if let Some(r) = b.strip_prefix(&[0xff, 0xfe]) { return utf16(r, false); }
    if let Some(r) = b.strip_prefix(&[0xfe, 0xff]) { return utf16(r, true); }
    match encoding { 1 => utf16(b, false), 2 => utf16(b, true), _ => String::from_utf8_lossy(b).into_owned() }
}

pub fn mui_candidates(module: &str, locale: &str) -> Vec<String> {
    let Some((dir, name)) = module.rsplit_once('\\') else { return Vec::new() };
    let primary = locale.split('-').next().unwrap_or("");
    let mut v: Vec<String> = [locale, primary, "en-US"].iter().filter(|l| !l.is_empty())
        .map(|l| format!("{dir}\\{l}\\{name}.mui")).collect();
    v.push(format!("{dir}\\{name}.mui"));
    v.dedup();
    v
}

pub fn resource_uris(map: &str, name: &str) -> Vec<String> {
    let full = if name.starts_with("ms-resource:") { name.to_string() }
        else if let Some(n) = name.strip_prefix('/') { format!("ms-resource:///{n}") }
        else { format!("{map}{name}") };
    let mut v = vec![full.clone()];
    if let Some(rest) = full.strip_prefix("ms-resource://") {
        if let Some((auth, path)) = rest.split_once('/') {
            if !auth.is_empty() {
                v.push(format!("ms-resource:///{auth}/{path}"));
                v.push(format!("ms-resource:///{path}"));
            }
        }
    }
    v
}

/// Windows.Foundation.Uri.EscapeComponent: everything but the unreserved characters becomes %XX of its UTF-8 bytes.
pub fn escape_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); }
    }
    out
}

/// Windows.Foundation.Uri.UnescapeComponent. Runs of %XX that are not valid UTF-8 stay as they are.
pub fn unescape_component(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), String::with_capacity(s.len()), 0);
    let hex = |i: usize| -> Option<u8> {
        if b.get(i) != Some(&b'%') { return None; }
        let d = |c: &u8| (*c as char).to_digit(16);
        Some((d(b.get(i + 1)?)? << 4 | d(b.get(i + 2)?)?) as u8)
    };
    while i < b.len() {
        let start = i;
        let mut run = Vec::new();
        while let Some(v) = hex(i) { run.push(v); i += 3; }
        if run.is_empty() {
            let c = s[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        } else {
            match String::from_utf8(run) { Ok(t) => out.push_str(&t), Err(_) => out.push_str(&s[start..i]) }
        }
    }
    out
}

pub fn unique_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) { return name.to_string(); }
    let (stem, ext) = match name.rfind('.') { Some(i) if i > 0 => (&name[..i], &name[i..]), _ => (name, "") };
    (2..).map(|n| format!("{stem} ({n}){ext}")).find(|c| !taken(c)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::{escape_component, unescape_component};
    #[test]
    fn components() {
        assert_eq!(escape_component("a b/ç~é.-_%"), "a%20b%2F%C3%A7~%C3%A9.-_%25");
        assert_eq!(unescape_component("a%20b%2F%C3%A7~%c3%a9.-_%25"), "a b/ç~é.-_%");
        assert_eq!(unescape_component("100%"), "100%");
        assert_eq!(unescape_component("%zz%4"), "%zz%4");
        assert_eq!(unescape_component("x%FFy%41"), "x%FFyA");
        assert_eq!(unescape_component("ğ%"), "ğ%");
        assert_eq!(unescape_component(""), "");
        for s in ["", "plain", "https://a/b?c=d&e=%20", "日本 語", "%%%", "🎵"] { assert_eq!(unescape_component(&escape_component(s)), s); }
    }
    #[test]
    fn unique() {
        assert_eq!(super::unique_name("a.txt", |_| false), "a.txt");
        assert_eq!(super::unique_name("a.txt", |n| n == "a.txt" || n == "a (2).txt"), "a (3).txt");
        assert_eq!(super::unique_name("dir", |n| n == "dir"), "dir (2)");
    }
    #[test]
    fn res_uris() {
        assert_eq!(super::resource_uris("ms-resource:///Resources/", "Ok"), ["ms-resource:///Resources/Ok"]);
        assert_eq!(super::resource_uris("ms-resource://Pkg/AMP.Services/Resources/", "Ok"),
            ["ms-resource://Pkg/AMP.Services/Resources/Ok", "ms-resource:///Pkg/AMP.Services/Resources/Ok", "ms-resource:///AMP.Services/Resources/Ok"]);
        assert_eq!(super::resource_uris("x", "/Files/a.png"), ["ms-resource:///Files/a.png"]);
    }
    use super::app_uri_path;
    #[test]
    fn mui_paths() {
        let v = super::mui_candidates("C:\\app\\Microsoft.UI.Xaml.dll", "fr-FR");
        assert_eq!(v, ["C:\\app\\fr-FR\\Microsoft.UI.Xaml.dll.mui", "C:\\app\\fr\\Microsoft.UI.Xaml.dll.mui", "C:\\app\\en-US\\Microsoft.UI.Xaml.dll.mui", "C:\\app\\Microsoft.UI.Xaml.dll.mui"]);
        assert!(super::mui_candidates("nodir.dll", "fr-FR").is_empty());
    }

    #[test]
    fn text_decoding() {
        use super::decode_text;
        assert_eq!(decode_text(b"\xef\xbb\xbf{\\rtf1}", 1), "{\\rtf1}");
        assert_eq!(decode_text(&[0xff, 0xfe, b'h', 0, b'i', 0], 0), "hi");
        assert_eq!(decode_text(&[0, b'h', 0, b'i'], 2), "hi");
        assert_eq!(decode_text("é".as_bytes(), 0), "é");
    }

    #[test]
    fn language_variants() {
        use super::pick_language_variant as pick;
        let files: Vec<String> = ["License.language-en-US.rtf", "License.language-fr.rtf", "License.language-fr-CA.rtf", "License.language-pt-BR.rtf", "Other.png"].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick("License.rtf", &files, "fr-CA").as_deref(), Some("License.language-fr-CA.rtf"));
        assert_eq!(pick("License.rtf", &files, "fr-FR").as_deref(), Some("License.language-fr.rtf"));
        assert_eq!(pick("License.rtf", &files, "pt-PT").as_deref(), Some("License.language-pt-BR.rtf"));
        assert_eq!(pick("License.rtf", &files, "de-DE").as_deref(), Some("License.language-en-US.rtf"));
        assert_eq!(pick("Missing.rtf", &files, "fr-FR"), None);
    }

    #[test]
    fn appx_uris() {
        assert_eq!(app_uri_path("ms-appx:///Assets/License.html", "C:\\app").as_deref(), Some("C:\\app\\Assets\\License.html"));
        assert_eq!(app_uri_path("ms-appx://pkg/a/b.txt?x=1", "C:\\app").as_deref(), Some("C:\\app\\a\\b.txt"));
        assert_eq!(app_uri_path("ms-appx:///../secret", "C:\\app"), None);
        assert_eq!(app_uri_path("https://example.com/x", "C:\\app"), None);
    }
}
