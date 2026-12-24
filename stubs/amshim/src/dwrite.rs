pub fn axes_to_wws(axes: &[(u32, f32)]) -> (u32, u32, u32) {
    let tag = |s: &[u8; 4]| u32::from_le_bytes(*s);
    let (mut weight, mut stretch, mut style) = (400, 5, 0);
    for &(t, v) in axes {
        if t == tag(b"wght") { weight = v.round().clamp(1.0, 999.0) as u32; }
        else if t == tag(b"wdth") {
            stretch = [50.0, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0f32].iter().position(|&w| v <= w).map_or(9, |i| i as u32 + 1);
        }
        else if t == tag(b"ital") && v >= 0.5 { style = 2; }
        else if t == tag(b"slnt") && v != 0.0 && style == 0 { style = 1; }
    }
    (weight, stretch, style)
}

pub fn strong_direction(text: &[u16]) -> Option<bool> {
    for c in char::decode_utf16(text.iter().copied()).flatten() {
        let u = c as u32;
        if matches!(u, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF) { return Some(true); }
        if c.is_alphabetic() { return Some(false); }
    }
    None
}

fn chars(text: &[u16]) -> impl Iterator<Item = (u32, usize)> + '_ {
    char::decode_utf16(text.iter().copied()).map(|c| match c { Ok(c) => (c as u32, c.len_utf16()), Err(_) => (0xfffd, 1) })
}
pub fn is_private_use(c: u32) -> bool { (0xe000..=0xf8ff).contains(&c) || c >= 0xf0000 }
pub fn is_ignorable(c: u32) -> bool {
    matches!(c, 0xad | 0x180b..=0x180f | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f | 0xfe00..=0xfe0f | 0xfeff | 0xe0000..=0xe0fff)
}
/// The glyphs that stand for a character which has nothing to draw (a variation selector, a direction mark) but which the font does not know.
/// `cluster` gives the first glyph of each unit of `text`.
pub fn unseen(text: &[u16], cluster: &[u16], ids: &[u16]) -> Vec<usize> {
    let (mut at, mut seen, mut found) = (0, None, Vec::new());
    for (c, n) in chars(text) {
        let g = cluster[at] as usize;
        if !is_ignorable(c) { seen = Some(g); } else if seen != Some(g) && ids.get(g) == Some(&0) { found.push(g); }
        at += n;
    }
    found
}
/// Glyphs of a text that runs to the left, as the same picture in a run to the right: how far left it begins, and the glyphs in order.
pub fn to_the_right(ids: &[u16], advances: &[f32], offsets: &[[f32; 2]]) -> (f32, Vec<u16>, Vec<f32>, Vec<[f32; 2]>) {
    (advances.iter().sum(), ids.iter().rev().copied().collect(), advances.iter().rev().copied().collect(), offsets.iter().rev().map(|o| [-o[0], o[1]]).collect())
}
pub fn is_skin_tone(c: u32) -> bool { (0x1f3fb..=0x1f3ff).contains(&c) }
/// How much of a text that was called simple is so, and whether its beginning is. A character that draws nothing or that changes the one before it
/// needs shaping, together with the one before it.
pub fn simple_part(text: &[u16]) -> (usize, bool) {
    let (mut at, mut before) = (0, 0);
    for (c, n) in chars(text) {
        if is_ignorable(c) || is_skin_tone(c) { return if before == 0 { (text.len(), false) } else { (before, true) }; }
        before = at;
        at += n;
    }
    (text.len(), true)
}
fn char_at(text: &[u16], i: usize) -> Option<(u32, usize)> { chars(text.get(i..)?).next() }
/// Does a sign begin at `i` that is meant in colour: an emoji by itself, one that asks for it (U+FE0F), one with a colour of skin, a key?
fn in_colour(text: &[u16], i: usize) -> bool {
    let Some((c, n)) = char_at(text, i) else { return false };
    let next = char_at(text, i + n).map_or(0, |e| e.0);
    match c {
        0x23 | 0x2a | 0x30..=0x39 => next == 0xfe0f && char_at(text, i + n + 1).is_some_and(|e| e.0 == 0x20e3),
        0..=0x1fff | 0x2122 => false,   // also the signs (c), (R) and TM: they belong to the text
        _ if next == 0xfe0e => false,
        _ if next == 0xfe0f || is_skin_tone(next) => true,
        0x231a..=0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd..=0x25fe | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267f | 0x2693 | 0x26a1 | 0x26aa..=0x26ab
        | 0x26bd..=0x26be | 0x26c4..=0x26c5 | 0x26ce | 0x26d4 | 0x26ea | 0x26f2..=0x26f3 | 0x26f5 | 0x26fa | 0x26fd | 0x2705 | 0x270a..=0x270b | 0x2728 | 0x274c | 0x274e
        | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b..=0x2b1c | 0x2b50 | 0x2b55 => true,
        _ => (0x1f000..0x20000).contains(&c),
    }
}
/// Where the first sign in colour begins.
pub fn first_in_colour(text: &[u16]) -> Option<usize> {
    let mut i = 0;
    while let Some((_, n)) = char_at(text, i) { if in_colour(text, i) { return Some(i); } i += n; }
    None
}
/// How much of the beginning of `text` is signs in colour that the font has, each with all that belongs to it.
pub fn colour_run(text: &[u16], has: impl Fn(u32) -> bool) -> usize {
    let mut i = 0;
    while let Some((c, n)) = char_at(text, i) {
        if !in_colour(text, i) || !has(c) { break; }
        i += n;
        while let Some((c, n)) = char_at(text, i) {
            if !is_ignorable(c) && !is_skin_tone(c) && c != 0x20e3 { break; }
            i += n;
            if c == 0x200d { if let Some((_, n)) = char_at(text, i).filter(|e| has(e.0)) { i += n; } }
        }
    }
    i
}
pub fn script_family(c: u32) -> Option<&'static str> {
    Some(match c {
        0x0590..=0x05ff | 0xfb1d..=0xfb4f => "Noto Sans Hebrew",
        0x0600..=0x06ff | 0x0750..=0x077f | 0x08a0..=0x08ff | 0xfb50..=0xfdff | 0xfe70..=0xfefe => "Noto Sans Arabic",
        0x0900..=0x097f | 0xa8e0..=0xa8ff => "Noto Sans Devanagari",
        0x0980..=0x09ff => "Noto Sans Bengali",
        0x0a00..=0x0a7f => "Noto Sans Gurmukhi",
        0x0a80..=0x0aff => "Noto Sans Gujarati",
        0x0b00..=0x0b7f => "Noto Sans Oriya",
        0x0b80..=0x0bff => "Noto Sans Tamil",
        0x0c00..=0x0c7f => "Noto Sans Telugu",
        0x0c80..=0x0cff => "Noto Sans Kannada",
        0x0d00..=0x0d7f => "Noto Sans Malayalam",
        0x0d80..=0x0dff => "Noto Sans Sinhala",
        0x0e00..=0x0e7f => "Noto Sans Thai",
        0x0e80..=0x0eff => "Noto Sans Lao",
        0x1000..=0x109f | 0xa9e0..=0xa9ff | 0xaa60..=0xaa7f => "Noto Sans Myanmar",
        0x1780..=0x17ff | 0x19e0..=0x19ff => "Noto Sans Khmer",
        0x1100..=0x11ff | 0x3130..=0x318f | 0xac00..=0xd7af => "Noto Sans CJK KR",
        _ => return None,
    })
}
pub fn split_run(text: &[u16], covered: impl Fn(u32) -> bool) -> (usize, bool) {
    let mut it = chars(text);
    let Some((c0, n0)) = it.next() else { return (0, true) };
    let first = covered(c0);
    let mut n = n0;
    // What draws nothing stays with the character before it: a text box mixes up the fonts of the text after a sign whose variation selector has another.
    for (c, u) in it { if !is_ignorable(c) && covered(c) != first { break; } n += u; }
    (n, first)
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::{axes_to_wws, chars, colour_run, first_in_colour, is_ignorable, is_private_use, script_family, split_run, strong_direction, unseen};
    use crate::extend::{add_interface, t_addref, t_qi, t_release};
    use crate::com::*;
    use std::ffi::c_void;

    const IID_IDWRITEFACTORY: Guid = Guid(0xb859ee5a, 0xd838, 0x4b5b, [0xa2, 0xe8, 0x1a, 0xdc, 0x7d, 0x93, 0xdb, 0x48]);
    const IID_IDWRITEFACTORY2: Guid = Guid(0x0439fc60, 0xca44, 0x4994, [0x8d, 0xee, 0x3a, 0x9a, 0xf7, 0xb7, 0x32, 0xec]);
    const IID_IDWRITEFACTORY6: Guid = Guid(0xf3744d80, 0x21f7, 0x42eb, [0xb3, 0x5d, 0x99, 0x5b, 0xc7, 0x2f, 0xc2, 0x23]);
    const IID_IDWRITEFONTFAMILY2: Guid = Guid(0x3ed49e77, 0xa398, 0x4261, [0xb9, 0xcf, 0xc1, 0x26, 0xc2, 0x13, 0x1e, 0xf3]);
    const IID_IDWRITEFONTLIST2: Guid = Guid(0xc0763a34, 0x77af, 0x445a, [0xb7, 0x35, 0x08, 0xc3, 0x7b, 0x0a, 0x5b, 0xf5]);

    unsafe extern "system" fn matching_fonts(fam: *mut Obj, axes: *const [u32; 2], n: u32, out: *mut *mut Obj) -> Hr {
        *out = std::ptr::null_mut();
        let pairs: Vec<(u32, f32)> = (0..n as usize).map(|i| { let a = *axes.add(i); (a[0], f32::from_bits(a[1])) }).collect();
        let (w, s, st) = axes_to_wws(&pairs);
        let mut list = std::ptr::null_mut();
        let hr = slot::<unsafe extern "system" fn(*mut Obj, u32, u32, u32, *mut *mut Obj) -> Hr>(fam, 8)(fam, w, s, st, &mut list);
        if hr < 0 { return hr; }
        let hr = slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(list, 0)(list, &IID_IDWRITEFONTLIST2, out);
        release(list);
        hr
    }

    const IID_ANALYZER1: Guid = Guid(0x80dad800, 0xe21f, 0x4e83, [0x96, 0xce, 0xbf, 0xcc, 0xe5, 0x00, 0xdb, 0x7c]);
    unsafe extern "system" fn justification_opportunities(_: *mut Obj, _face: *mut Obj, _em: f32, _sa: u64, _len: u32, glyphs: u32,
        _text: *const u16, _cmap: *const u16, _props: *const u16, out: *mut [u32; 4]) -> Hr {
        if out.is_null() { return E_INVALIDARG; }
        std::ptr::write_bytes(out, 0, glyphs as usize);
        S_OK
    }
    unsafe extern "system" fn justify_advances(_: *mut Obj, _width: f32, glyphs: u32, _jo: *const [u32; 4], adv: *const f32, off: *const [f32; 2],
        out_adv: *mut f32, out_off: *mut [f32; 2]) -> Hr {
        if adv.is_null() || out_adv.is_null() { return E_INVALIDARG; }
        std::ptr::copy(adv, out_adv, glyphs as usize);
        if !off.is_null() && !out_off.is_null() { std::ptr::copy(off, out_off, glyphs as usize); }
        S_OK
    }
    unsafe extern "system" fn justified_glyphs(_: *mut Obj, _face: *mut Obj, _em: f32, _sa: u64, len: u32, glyphs: u32, max: u32,
        cmap: *const u16, ids: *const u16, _adv: *const f32, jadv: *const f32, joff: *const [f32; 2], _props: *const u16,
        actual: *mut u32, out_cmap: *mut u16, out_ids: *mut u16, out_adv: *mut f32, out_off: *mut [f32; 2]) -> Hr {
        if actual.is_null() { return E_INVALIDARG; }
        *actual = glyphs;
        if max < glyphs { return 0x8007_007Au32 as i32; }
        std::ptr::copy(cmap, out_cmap, len as usize);
        std::ptr::copy(ids, out_ids, glyphs as usize);
        std::ptr::copy(jadv, out_adv, glyphs as usize);
        std::ptr::copy(joff, out_off, glyphs as usize);
        S_OK
    }
    type Shape = unsafe extern "system" fn(*mut Obj, *const u16, u32, *mut Obj, i32, i32, *const c_void, *const u16, *mut Obj, *const c_void, *const u32, u32,
        u32, *mut u16, *mut u16, *mut u16, *mut u16, *mut u32) -> Hr;
    static SHAPE: std::sync::OnceLock<Shape> = std::sync::OnceLock::new();
    /// Windows gives a character that draws nothing the glyph of a space without width when the font does not know it. Wine gives it the
    /// font's sign for a missing character, which is a box in the app's font: after the (c) in Settings, for one.
    unsafe extern "system" fn glyphs(this: *mut Obj, text: *const u16, len: u32, face: *mut Obj, sideways: i32, rtl: i32, sa: *const c_void, locale: *const u16,
        digits: *mut Obj, features: *const c_void, lengths: *const u32, ranges: u32, max: u32, cluster: *mut u16, tprops: *mut u16, ids: *mut u16, props: *mut u16,
        actual: *mut u32) -> Hr {
        let hr = SHAPE.get().unwrap()(this, text, len, face, sideways, rtl, sa, locale, digits, features, lengths, ranges, max, cluster, tprops, ids, props, actual);
        if hr != S_OK || len == 0 { return hr; }
        let (n, ids) = (len as usize, std::slice::from_raw_parts_mut(ids, *actual as usize));
        let found = unseen(std::slice::from_raw_parts(text, n), std::slice::from_raw_parts(cluster, n), ids);
        let mut space = 0u16;
        if found.is_empty() || slot::<unsafe extern "system" fn(*mut Obj, *const u32, u32, *mut u16) -> Hr>(face, 11)(face, &0x20, 1, &mut space) != S_OK || space == 0 { return hr; }
        for g in found {
            ids[g] = space;
            *props.add(g) |= ZERO_WIDTH;
        }
        hr
    }
    type Complexity = unsafe extern "system" fn(*mut Obj, *const u16, u32, *mut Obj, *mut i32, *mut u32, *mut u16) -> Hr;
    static COMPLEXITY: std::sync::OnceLock<Complexity> = std::sync::OnceLock::new();
    /// XAML draws text that is called simple with the font's plain glyphs and never asks for shaping, so `glyphs` does not see it. Wine calls a
    /// character that draws nothing simple as well, and one that joins two emoji to one. The simple part ends before these.
    unsafe extern "system" fn complexity(this: *mut Obj, text: *const u16, len: u32, face: *mut Obj, simple: *mut i32, read: *mut u32, ids: *mut u16) -> Hr {
        let hr = COMPLEXITY.get().unwrap()(this, text, len, face, simple, read, ids);
        if hr != S_OK || text.is_null() || simple.is_null() || read.is_null() || *simple == 0 { return hr; }
        let t = std::slice::from_raw_parts(text, (*read).min(len) as usize);
        let (n, is) = super::simple_part(t);
        (*read, *simple) = (n as u32, is as i32);
        hr
    }
    type Translate = unsafe extern "system" fn(*mut Obj, u64, *const c_void, *const c_void, u32, i32, *const c_void, u32, *mut *mut Obj) -> Hr;
    static TRANSLATE: std::sync::OnceLock<Translate> = std::sync::OnceLock::new();
    /// XAML asks for the layers of a coloured character in every format there is. Wine knows outlines only (the lowest three bits) and refuses the
    /// whole question when another one is named, which ends the app. A font with outlines in layers is all that is offered here.
    unsafe extern "system" fn translate(this: *mut Obj, origin: u64, run: *const c_void, desc: *const c_void, formats: u32, mode: i32, transform: *const c_void,
        palette: u32, out: *mut *mut Obj) -> Hr {
        // Wine also forgets in its layers that a text runs to the left and draws each emoji one place too far right.
        let mut turned = *(run as *const GlyphRun);
        let (n, mut origin) = (turned.count as usize, origin);
        let kept;
        if turned.bidi & 1 != 0 && n > 0 && turned.sideways == 0 && !turned.ids.is_null() && !turned.advances.is_null() {
            let of = |p: *const [f32; 2]| if p.is_null() { &[][..] } else { std::slice::from_raw_parts(p, n) };
            kept = super::to_the_right(std::slice::from_raw_parts(turned.ids, n), std::slice::from_raw_parts(turned.advances, n), of(turned.offsets));
            origin = origin >> 32 << 32 | (f32::from_bits(origin as u32) - kept.0).to_bits() as u64;
            (turned.ids, turned.advances, turned.bidi) = (kept.1.as_ptr(), kept.2.as_ptr(), 0);
            if !turned.offsets.is_null() { turned.offsets = kept.3.as_ptr(); }
        }
        let hr = TRANSLATE.get().unwrap()(this, origin, &turned as *const _ as *const c_void, desc, formats & 7, mode, transform, palette, out);
        if hr == S_OK && !(*out).is_null() {
            let real = slot::<LayerRun>(*out, 5);
            if real as usize != layer as usize { LAYER.get_or_init(|| real); patch_vtbl(*out, 5, layer as *const ()); }
        }
        hr
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GlyphRun { face: *mut Obj, em: f32, count: u32, ids: *const u16, advances: *const f32, offsets: *const [f32; 2], sideways: i32, bidi: u32 }
    type LayerRun = unsafe extern "system" fn(*mut Obj, *mut *mut u32) -> Hr;
    static LAYER: std::sync::OnceLock<LayerRun> = std::sync::OnceLock::new();
    /// Wine leaves the format of a layer at 0, "none", and XAML does not draw such a layer.
    unsafe extern "system" fn layer(this: *mut Obj, out: *mut *mut u32) -> Hr {
        let hr = LAYER.get().unwrap()(this, out);
        if hr == S_OK && !(*out).is_null() {
            let format = (*out).add(22);   // DWRITE_COLOR_GLYPH_RUN1.glyphImageFormat, 88 bytes in
            if *format == 0 { *format = 4; }   // DWRITE_GLYPH_IMAGE_FORMATS_COLR
        }
        hr
    }
    const ZERO_WIDTH: u16 = 1 << 6;   // DWRITE_SHAPING_GLYPH_PROPERTIES.isZeroWidthSpace
    const IID_PRIVATE_ANALYZER: Guid = Guid(0xb7e6163e, 0x7f46, 0x43b4, [0x84, 0xb3, 0xe4, 0xe6, 0x24, 0x9c, 0x36, 0x5e]);

    unsafe extern "system" fn reading_direction(_: *mut Obj, src: *mut Obj, pos: u32, len: u32, dir: *mut u32, ambiguous: *mut i32) -> Hr {
        let mut text = Vec::new();
        let mut at = pos;
        while !src.is_null() && at < pos.saturating_add(len) {
            let (mut p, mut n) = (std::ptr::null::<u16>(), 0u32);
            if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *const u16, *mut u32) -> Hr>(src, 3)(src, at, &mut p, &mut n) < 0 || p.is_null() || n == 0 { break; }
            let n = n.min(pos + len - at);
            text.extend_from_slice(std::slice::from_raw_parts(p, n as usize));
            at += n;
        }
        let d = strong_direction(&text);
        if !dir.is_null() { *dir = d.unwrap_or(false) as u32; }
        if !ambiguous.is_null() { *ambiguous = d.is_none() as i32; }
        S_OK
    }
    static PRIVATE_ANALYZER_VTBL: Vtbl<4> = Vtbl([t_qi::<0> as *const (), t_addref::<0> as *const (), t_release::<0> as *const (), reading_direction as *const ()]);

    unsafe extern "system" fn layout_axes(l: *mut Obj, axes: *const [u32; 2], n: u32, range: u64) -> Hr {
        let pairs: Vec<(u32, f32)> = (0..n as usize).map(|i| { let a = *axes.add(i); (a[0], f32::from_bits(a[1])) }).collect();
        let (w, st, sy) = axes_to_wws(&pairs);
        type Set = unsafe extern "system" fn(*mut Obj, u32, u64) -> Hr;
        let hr = slot::<Set>(l, 32)(l, w, range);
        if hr < 0 { return hr; }
        let hr = slot::<Set>(l, 33)(l, sy, range);
        if hr < 0 { return hr; }
        slot::<Set>(l, 34)(l, st, range)
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
    }

    unsafe extern "system" fn add_mappings(_: *mut Obj, _fallback: *mut Obj) -> Hr { S_OK }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
    static SYSTEM_FONTS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    unsafe fn family_font(coll: *mut Obj, name: &[u16], weight: u32, style: u32, stretch: u32) -> *mut Obj {
        if coll.is_null() { return std::ptr::null_mut(); }
        let (mut idx, mut exists) = (0u32, 0i32);
        let mut name = name.to_vec();
        name.push(0);
        if slot::<unsafe extern "system" fn(*mut Obj, *const u16, *mut u32, *mut i32) -> Hr>(coll, 5)(coll, name.as_ptr(), &mut idx, &mut exists) < 0 || exists == 0 { return std::ptr::null_mut(); }
        let mut fam = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr>(coll, 4)(coll, idx, &mut fam) < 0 || fam.is_null() { return std::ptr::null_mut(); }
        let mut font = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, u32, u32, u32, *mut *mut Obj) -> Hr>(fam, 7)(fam, weight, stretch, style, &mut font);
        release(fam);
        font
    }
    unsafe fn has_char(font: *mut Obj, c: u32) -> bool {
        let mut b = 0i32;
        !font.is_null() && slot::<unsafe extern "system" fn(*mut Obj, u32, *mut i32) -> Hr>(font, 12)(font, c, &mut b) >= 0 && b != 0
    }
    unsafe fn source_text<'a>(src: *mut Obj, pos: u32, len: u32) -> &'a [u16] {
        let (mut p, mut n) = (std::ptr::null::<u16>(), 0u32);
        if src.is_null() || slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *const u16, *mut u32) -> Hr>(src, 3)(src, pos, &mut p, &mut n) < 0 || p.is_null() { return &[]; }
        std::slice::from_raw_parts(p, n.min(len) as usize)
    }
    const EMOJI: &str = "Verger Emoji";
    const FALLBACK_FAMILIES: [&str; 12] = ["Noto Sans CJK JP", "Yu Gothic UI", "Meiryo UI", "MS Gothic", "Noto Sans CJK SC", "Droid Sans Fallback",
        EMOJI, "Noto Sans Symbols2", "Noto Sans Symbols", "Noto Sans Math", "Noto Music", "DejaVu Sans"];
    unsafe fn font_for_char(c: u32, weight: u32, style: u32, stretch: u32) -> *mut Obj {
        let system = SYSTEM_FONTS.get().map_or(std::ptr::null_mut(), |&c| c as *mut Obj);
        if system.is_null() { return std::ptr::null_mut(); }
        for name in script_family(c).into_iter().chain(FALLBACK_FAMILIES) {
            let f = family_font(system, &wide(name), weight, style, stretch);
            if has_char(f, c) { return f; }
            if !f.is_null() { release(f); }
        }
        std::ptr::null_mut()
    }
    /// The sign asked for last that is not in the text's own font, 0 if it is: for each kind of object that asks (its table of functions). A text box
    /// (WinUIEdit) asks for one character at a time and does not say what stands before it, and the texts of the page are asked for in between.
    thread_local!(static LAST: std::cell::RefCell<Vec<(usize, u32)>> = const { std::cell::RefCell::new(Vec::new()) });
    /// Set beside a sign that was given the font of the emoji.
    const COLOURED: u32 = 1 << 31;
    fn last_sign(who: usize) -> u32 { LAST.with(|l| l.borrow().iter().find(|e| e.0 == who).map_or(0, |e| e.1)) }
    fn keep_sign(who: usize, c: u32) { LAST.with(|l| { let mut l = l.borrow_mut(); if let Some(e) = l.iter_mut().find(|e| e.0 == who) { e.1 = c; } else if l.len() < 16 { l.push((who, c)); } }) }
    unsafe fn map_run(src: *mut Obj, pos: u32, len: u32, base: *mut Obj, family: *const u16, weight: u32, style: u32, stretch: u32) -> (*mut Obj, u32) {
        let primary = pick_font(base, family, weight, style, stretch);
        let text = source_text(src, pos, len);
        if text.is_empty() || primary.is_null() { return (primary, len); }
        let asks = (*src).vtbl as usize;
        // Signs in colour first: other fonts have many of them in one colour.
        let text = match first_in_colour(text) {
            Some(0) => {
                let f = family_font(SYSTEM_FONTS.get().map_or(std::ptr::null_mut(), |&c| c as *mut Obj), &wide(EMOJI), weight, style, stretch);
                let n = if f.is_null() { 0 } else { colour_run(text, |c| has_char(f, c)) };
                if n > 0 { keep_sign(asks, chars(text).next().map_or(0, |c| c.0 | COLOURED)); release(primary); return (f, n as u32); }
                if !f.is_null() { release(f); }
                text
            }
            Some(n) => &text[..n],
            None => text,
        };
        // What draws nothing gets the font of the sign asked for just before.
        let last = last_sign(asks);
        if last != 0 && chars(text).all(|c| is_ignorable(c.0)) {
            let alt = if last & COLOURED != 0 { family_font(SYSTEM_FONTS.get().map_or(std::ptr::null_mut(), |&c| c as *mut Obj), &wide(EMOJI), weight, style, stretch) }
                else { font_for_char(last, weight, style, stretch) };
            if !alt.is_null() { release(primary); return (alt, text.len() as u32); }
        }
        let (n, covered) = split_run(text, |c| c < 0x20 || is_private_use(c) || is_ignorable(c) || has_char(primary, c));
        let c0 = chars(text).next().map_or(0, |c| c.0);
        if covered { if !is_private_use(c0) { keep_sign(asks, 0); } return (primary, n as u32); }
        let alt = font_for_char(c0, weight, style, stretch);
        keep_sign(asks, if alt.is_null() { 0 } else { c0 });
        static TOLD: std::sync::Once = std::sync::Once::new();
        TOLD.call_once(|| crate::diag::trace(&format!("dwrite: fallback for U+{c0:04X}: {}", if alt.is_null() { "none" } else { "found" })));
        if alt.is_null() { return (primary, n as u32); }
        release(primary);
        let (m, _) = split_run(&text[..n], |c| !has_char(alt, c));
        (alt, m as u32)
    }
    unsafe extern "system" fn map_characters(_: *mut Obj, src: *mut Obj, pos: u32, len: u32, base: *mut Obj, family: *const u16,
        weight: u32, style: u32, stretch: u32, mapped_len: *mut u32, font: *mut *mut Obj, scale: *mut f32) -> Hr {
        let (f, n) = map_run(src, pos, len, base, family, weight, style, stretch);
        *font = f;
        *mapped_len = n.max(1).min(len);
        *scale = 1.0;
        S_OK
    }
    const IID_IDWRITEFONTFALLBACK1: Guid = Guid(0x2397599d, 0xdd0d, 0x4681, [0xbd, 0x6a, 0xf4, 0xf3, 0x1e, 0xaa, 0xde, 0x77]);
    const IID_IDWRITEFONTFACE5: Guid = Guid(0x98eff3a5, 0xb667, 0x479a, [0xb1, 0x45, 0xe2, 0xfa, 0x5b, 0x9f, 0xdc, 0x29]);
    unsafe extern "system" fn map_characters1(_: *mut Obj, src: *mut Obj, pos: u32, len: u32, base: *mut Obj, family: *const u16,
        axes: *const [u32; 2], n: u32, mapped_len: *mut u32, scale: *mut f32, face: *mut *mut Obj) -> Hr {
        let pairs: Vec<(u32, f32)> = (0..n as usize).map(|i| { let a = *axes.add(i); (a[0], f32::from_bits(a[1])) }).collect();
        let (w, st, sy) = axes_to_wws(&pairs);
        let (f, n) = map_run(src, pos, len, base, family, w, sy, st);
        *face = std::ptr::null_mut();
        if !f.is_null() {
            let mut ff = std::ptr::null_mut();
            if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(f, 13)(f, &mut ff) >= 0 && !ff.is_null() {
                *face = qi(ff, &IID_IDWRITEFONTFACE5);
                release(ff);
            }
            release(f);
        }
        *mapped_len = n.max(1).min(len);
        *scale = 1.0;
        S_OK
    }
    // XAML asks a font that has kerning pairs also about a single glyph. Wine refuses that, and XAML ends the program.
    type Kerning = unsafe extern "system" fn(*mut Obj, u32, *const u16, *mut i32) -> Hr;
    static KERNING: std::sync::OnceLock<Kerning> = std::sync::OnceLock::new();
    unsafe extern "system" fn kerning(this: *mut Obj, n: u32, ids: *const u16, out: *mut i32) -> Hr {
        if n == 1 && !ids.is_null() && !out.is_null() { *out = 0; return S_OK; }
        KERNING.get().unwrap()(this, n, ids, out)
    }
    // The text box asks for the upright forms of Chinese, Japanese and Korean glyphs. Wine follows an empty pointer there. Without them the
    // glyphs stay as they are, which is right for text that runs from left to right.
    unsafe extern "system" fn vertical_forms(_: *mut Obj, n: u32, ids: *const u16, out: *mut u16) -> Hr {
        if ids.is_null() || out.is_null() { return if n == 0 { S_OK } else { E_INVALIDARG }; }
        std::ptr::copy(ids, out, n as usize);
        S_OK
    }
    const IID_IDWRITEFONTFACE1: Guid = Guid(0xa71efdb4, 0x9fdb, 0x4838, [0xad, 0x90, 0xcf, 0xc3, 0xbe, 0x8c, 0x3d, 0xaf]);
    /// All font faces share one table.
    unsafe fn patch_face(family: *mut Obj) {
        let (mut font, mut face) = (std::ptr::null_mut(), std::ptr::null_mut());
        if slot::<unsafe extern "system" fn(*mut Obj, u32, u32, u32, *mut *mut Obj) -> Hr>(family, 7)(family, 400, 5, 0, &mut font) < 0 || font.is_null() { return; }
        if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(font, 13)(font, &mut face) >= 0 && !face.is_null() {
            let f1 = qi(face, &IID_IDWRITEFONTFACE1);
            if !f1.is_null() {
                KERNING.get_or_init(|| slot(f1, 25));
                patch_vtbl(f1, 25, kerning as *const ());
                patch_vtbl(f1, 28, vertical_forms as *const ());
                release(f1);
            }
            release(face);
        }
        release(font);
    }
    unsafe fn patch_fallback(fb: *mut Obj) {
        patch_vtbl(fb, 3, map_characters as *const ());
        let f1 = qi(fb, &IID_IDWRITEFONTFALLBACK1);
        if !f1.is_null() { patch_vtbl(f1, 4, map_characters1 as *const ()); release(f1); }
    }
    unsafe fn pick_font(base: *mut Obj, family: *const u16, weight: u32, style: u32, stretch: u32) -> *mut Obj {
        let name: Vec<u16> = if family.is_null() { Vec::new() } else { std::slice::from_raw_parts(family, (0..).take_while(|&i| *family.add(i) != 0).count()).to_vec() };
        let system = SYSTEM_FONTS.get().map_or(std::ptr::null_mut(), |&c| c as *mut Obj);
        let mut f = family_font(base, &name, weight, style, stretch);
        if f.is_null() { f = family_font(system, &name, weight, style, stretch); }
        for alt in ["Segoe UI", "Tahoma", "Liberation Sans", "DejaVu Sans", "Arial"] {
            if !f.is_null() { break; }
            f = family_font(system, &wide(alt), weight, style, stretch);
        }
        if f.is_null() && !system.is_null() {
            let mut fam = std::ptr::null_mut();
            if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr>(system, 4)(system, 0, &mut fam) >= 0 && !fam.is_null() {
                slot::<unsafe extern "system" fn(*mut Obj, u32, u32, u32, *mut *mut Obj) -> Hr>(fam, 7)(fam, weight, stretch, style, &mut f);
                release(fam);
            }
        }
        f
    }

    #[no_mangle]
    pub unsafe extern "system" fn DWriteCreateFactory(ty: u32, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        let name: Vec<u16> = "dwrite.dll\0".encode_utf16().collect();
        let f = GetProcAddress(LoadLibraryW(name.as_ptr()), b"DWriteCreateFactory\0".as_ptr());
        if f.is_null() { return E_NOTIMPL; }
        let real: unsafe extern "system" fn(u32, *const Guid, *mut *mut Obj) -> Hr = std::mem::transmute(f);
        let hr = real(ty, iid, out);
        static ONCE: std::sync::Once = std::sync::Once::new();
        if hr >= 0 {
            ONCE.call_once(|| {
                let mut fac = std::ptr::null_mut();
                if real(0, &IID_IDWRITEFACTORY, &mut fac) < 0 { return; }
                for ty in 0..2 {   // shared and isolated factories have a table of their own
                    let mut f = std::ptr::null_mut();
                    if real(ty, &IID_IDWRITEFACTORY6, &mut f) >= 0 && !f.is_null() {
                        TRANSLATE.get_or_init(|| slot(f, 40));
                        patch_vtbl(f, 40, translate as *const ());
                        release(f);
                    }
                }
                let f6 = qi(fac, &IID_IDWRITEFACTORY6);
                if !f6.is_null() {
                    for model in 0..2 {
                        let mut c = std::ptr::null_mut();
                        slot::<unsafe extern "system" fn(*mut Obj, i32, i32, *mut *mut Obj) -> Hr>(f6, 51)(f6, 0, model, &mut c);
                    }
                    release(f6);
                }
                let mut coll = std::ptr::null_mut();
                if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj, i32) -> Hr>(fac, 3)(fac, &mut coll, 0) >= 0 {
                    let mut fam = std::ptr::null_mut();
                    if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr>(coll, 4)(coll, 0, &mut fam) >= 0 {
                        patch_face(fam);
                        if KERNING.get().is_none() { crate::diag::trace("dwrite: no font face to repair"); }
                        let f2 = qi(fam, &IID_IDWRITEFONTFAMILY2);
                        if !f2.is_null() { patch_vtbl(f2, 12, matching_fonts as *const ()); release(f2); }
                        release(fam);
                    }
                    if SYSTEM_FONTS.set(coll as usize).is_err() { release(coll); }
                }
                let (mut fmt, mut lay) = (std::ptr::null_mut(), std::ptr::null_mut());
                let fam: Vec<u16> = "Tahoma\0".encode_utf16().collect();
                let loc: Vec<u16> = "en-us\0".encode_utf16().collect();
                if slot::<unsafe extern "system" fn(*mut Obj, *const u16, *mut Obj, u32, u32, u32, f32, *const u16, *mut *mut Obj) -> Hr>(fac, 15)(
                    fac, fam.as_ptr(), std::ptr::null_mut(), 400, 0, 5, 12.0, loc.as_ptr(), &mut fmt) >= 0 {
                    if slot::<unsafe extern "system" fn(*mut Obj, *const u16, u32, *mut Obj, f32, f32, *mut *mut Obj) -> Hr>(fac, 18)(
                        fac, fam.as_ptr(), 1, fmt, 100.0, 100.0, &mut lay) >= 0 {
                        patch_vtbl(lay, 84, layout_axes as *const ());
                        release(lay);
                    }
                    release(fmt);
                }
                let f2 = qi(fac, &IID_IDWRITEFACTORY2);
                if !f2.is_null() {
                    let mut b = std::ptr::null_mut();
                    if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(f2, 27)(f2, &mut b) >= 0 && !b.is_null() {
                        patch_vtbl(b, 4, add_mappings as *const ());
                        let mut fb = std::ptr::null_mut();
                        if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(b, 5)(b, &mut fb) >= 0 && !fb.is_null() {
                            patch_fallback(fb);
                            release(fb);
                        }
                        release(b);
                    }
                    let mut fb = std::ptr::null_mut();
                    if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(f2, 26)(f2, &mut fb) >= 0 && !fb.is_null() {
                        patch_fallback(fb);
                        release(fb);
                    }
                    release(f2);
                }
                let mut an = std::ptr::null_mut();
                if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(fac, 21)(fac, &mut an) >= 0 && !an.is_null() {
                    add_interface(an, &[], IID_PRIVATE_ANALYZER, &PRIVATE_ANALYZER_VTBL.0);
                    let a1 = qi(an, &IID_ANALYZER1);
                    if !a1.is_null() {
                        SHAPE.get_or_init(|| slot(a1, 7));
                        patch_vtbl(a1, 7, glyphs as *const ());
                        COMPLEXITY.get_or_init(|| slot(a1, 15));
                        patch_vtbl(a1, 15, complexity as *const ());
                        patch_vtbl(a1, 16, justification_opportunities as *const ());
                        patch_vtbl(a1, 17, justify_advances as *const ());
                        patch_vtbl(a1, 18, justified_glyphs as *const ());
                        release(a1);
                    }
                    release(an);
                }
                release(fac);
            });
        }
        hr
    }
}

#[cfg(test)]
mod tests {
    use super::{axes_to_wws, script_family, strong_direction};
    #[test]
    fn script_families() {
        assert_eq!(script_family('ह' as u32), Some("Noto Sans Devanagari"));
        assert_eq!(script_family('ਅ' as u32), Some("Noto Sans Gurmukhi"));
        assert_eq!(script_family('آ' as u32), Some("Noto Sans Arabic"));
        assert_eq!(script_family('한' as u32), Some("Noto Sans CJK KR"));
        assert_eq!(script_family('a' as u32), None);
        assert_eq!(script_family(0xfe0f), None);
    }
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

    #[test]
    fn direction() {
        assert_eq!(strong_direction(&w("  12, Hello")), Some(false));
        assert_eq!(strong_direction(&w("(שלום) abc")), Some(true));
        assert_eq!(strong_direction(&w("مرحبا")), Some(true));
        assert_eq!(strong_direction(&w("123 !?")), None);
        assert_eq!(strong_direction(&w("日本語")), Some(false));
    }
    fn t(s: &[u8; 4]) -> u32 { u32::from_le_bytes(*s) }

    #[test]
    fn axes() {
        assert_eq!(axes_to_wws(&[]), (400, 5, 0));
        assert_eq!(axes_to_wws(&[(t(b"wght"), 700.0), (t(b"wdth"), 100.0), (t(b"ital"), 0.0), (t(b"slnt"), 0.0)]), (700, 5, 0));
        assert_eq!(axes_to_wws(&[(t(b"wght"), 349.6), (t(b"ital"), 1.0)]), (350, 5, 2));
        assert_eq!(axes_to_wws(&[(t(b"wdth"), 75.0), (t(b"slnt"), -10.0)]), (400, 3, 1));
        assert_eq!(axes_to_wws(&[(t(b"wdth"), 300.0)]), (400, 9, 0));
        assert_eq!(t(b"wght"), 0x74686777);
    }
    #[test]
    fn characters_without_a_picture() {
        let hidden = |t: &str, cluster: &[u16], ids: &[u16]| super::unseen(&w(t), cluster, ids);
        assert_eq!(hidden("\u{a9}\u{fe0f} 2", &[0, 1, 2, 3], &[1506, 0, 3, 40]), [1]);
        assert_eq!(hidden("a\u{200e}\u{200d}b", &[0, 1, 2, 3], &[587, 0, 17, 650]), [1], "a glyph of its own stays");
        assert_eq!(hidden("\u{1f3b5}\u{fe0f}x", &[0, 0, 1, 2], &[0, 0, 7]), [1], "the box of the emoji itself stays");
        assert_eq!(hidden("\u{1f3b5}\u{fe0f}x", &[0, 0, 0, 1], &[0, 7]), [0usize; 0], "also when it shares its cluster");
        assert_eq!(hidden("\u{fe0f}", &[0], &[0]), [0]);
        assert_eq!(super::to_the_right(&[7, 8], &[12.0, 3.0], &[[1.0, 2.0], [0.0, 0.0]]), (15.0, vec![8, 7], vec![3.0, 12.0], vec![[-0.0, 0.0], [-1.0, 2.0]]));
        let part = |t: &str| super::simple_part(&t.encode_utf16().collect::<Vec<_>>());
        assert_eq!((part("Copyright \u{a9}\u{fe0f} 2022"), part("\u{fe0f}\u{200e} 2022"), part(" 2022"), part("")), ((10, true), (7, false), (5, true), (0, true)));
        assert_eq!((part("\u{1f468}\u{200d}\u{1f469}"), part("x\u{1f44d}\u{1f3fd}"), part("a\u{fe0f}")), ((5, false), (1, true), (2, false)));
    }
    #[test]
    fn signs_in_colour() {
        use super::{colour_run, first_in_colour};
        let has = |c: u32| c != 0x1f9ff;
        for (text, at, n) in [("⚽", 0, 1), ("☀️ a", 0, 2), ("1️⃣2️⃣ x", 0, 6), ("👍🏽👨‍👩‍👧x", 0, 12), ("🇹🇷🇹🇷", 0, 8), ("☝🏽", 0, 3), ("🧿a", 0, 0)] {
            assert_eq!((first_in_colour(&w(text)), colour_run(&w(text), has)), (Some(at), n), "{text}");
        }
        for text in ["☀ a", "123 #1 *", "© ®️ ™️", "告白 사랑", "♥︎", ""] { assert_eq!((first_in_colour(&w(text)), colour_run(&w(text), has)), (None, 0), "{text}"); }
        assert_eq!(first_in_colour(&w("Top 10 ❤️")), Some(7));
    }
    #[test]
    fn split_run_by_coverage() {
        let t: Vec<u16> = "ab告白cd".encode_utf16().collect();
        let latin = |c: u32| c < 0x80;
        assert_eq!(super::split_run(&t, latin), (2, true));
        assert_eq!(super::split_run(&t[2..], latin), (2, false));
        let sun: Vec<u16> = "\u{2600}\u{fe0f} a".encode_utf16().collect();
        assert_eq!(super::split_run(&sun, latin), (2, false), "a sign and its variation selector stay together");
        assert_eq!(super::split_run(&sun[1..], |c| latin(c) || super::is_ignorable(c)), (3, true));
        let emoji: Vec<u16> = "😀x".encode_utf16().collect();
        assert_eq!(super::split_run(&emoji, latin), (2, false));
        assert_eq!(super::split_run(&[], latin), (0, true));
        assert!(super::is_private_use(0xe712) && super::is_private_use(0x10278a) && !super::is_private_use(0x544a));
        assert!(super::is_ignorable(0xfe0f) && super::is_ignorable(0x200d) && super::is_ignorable(0xe0101) && !super::is_ignorable(0x2699));
    }
}
