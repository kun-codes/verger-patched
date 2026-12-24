pub type Rect = [f32; 4];

fn normalize(r: Rect) -> Rect { [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])] }

pub fn transform_rect(r: Rect, m: Option<&[f32; 6]>) -> Option<Rect> {
    let Some(m) = m else { return Some(normalize(r)) };
    if m[1] != 0.0 || m[2] != 0.0 { return None; }
    Some(normalize([r[0] * m[0] + m[4], r[1] * m[3] + m[5], r[2] * m[0] + m[4], r[3] * m[3] + m[5]]))
}

pub fn intersect(a: Rect, b: Rect) -> Option<Rect> {
    let (a, b) = (normalize(a), normalize(b));
    let r = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    (r[0] < r[2] && r[1] < r[3]).then_some(r)
}

pub fn layer_clip(content: Rect, mask: Option<Rect>, opacity: f32) -> Rect {
    const BIG: f32 = 1.0e7;
    let c = normalize(content).map(|v| v.clamp(-BIG, BIG));
    if opacity <= 0.0 { return [0.0; 4]; }
    match mask { None => c, Some(m) => intersect(c, m).unwrap_or([0.0; 4]) }
}

pub fn shadow(src: &[u8], w: usize, h: usize, sigma: f32, color: [f32; 4]) -> (Vec<u8>, usize, usize, usize) {
    let sigma = sigma.clamp(0.0, 250.0);
    let pad = (3.0 * sigma).ceil() as usize;
    let (w2, h2) = (w + 2 * pad, h + 2 * pad);
    let mut a = vec![0f32; w2 * h2];
    for y in 0..h { for x in 0..w { a[(y + pad) * w2 + x + pad] = src[(y * w + x) * 4 + 3] as f32 / 255.0; } }
    if sigma > 0.0 {
        let k: Vec<f32> = (-(pad as i32)..=pad as i32).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
        let sum: f32 = k.iter().sum();
        let k: Vec<f32> = k.iter().map(|v| v / sum).collect();
        let blur = |a: &[f32], step: usize, len: usize, lines: usize, stride: usize| {
            let mut o = vec![0f32; a.len()];
            for l in 0..lines { for i in 0..len {
                let mut acc = 0.0;
                for (j, kv) in k.iter().enumerate() {
                    let t = i as i64 + j as i64 - pad as i64;
                    if t >= 0 && (t as usize) < len { acc += kv * a[l * stride + t as usize * step]; }
                }
                o[l * stride + i * step] = acc;
            } }
            o
        };
        a = blur(&a, 1, w2, h2, w2);
        a = blur(&a, w2, h2, w2, 1);
    }
    let c = color.map(|v| v.clamp(0.0, 1.0));
    let mut out = vec![0u8; w2 * h2 * 4];
    for (p, av) in out.chunks_exact_mut(4).zip(&a) {
        let al = av * c[3];
        p.copy_from_slice(&[c[2] * al, c[1] * al, c[0] * al, al].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8));
    }
    (out, w2, h2, pad)
}

pub fn clip_polygon(poly: &[[f32; 2]], r: Rect) -> Vec<[f32; 2]> {
    let r = normalize(r);
    let mut out = poly.to_vec();
    for (axis, bound, greater) in [(0usize, r[0], true), (0, r[2], false), (1, r[1], true), (1, r[3], false)] {
        let input = std::mem::take(&mut out);
        let inside = |p: &[f32; 2]| if greater { p[axis] >= bound } else { p[axis] <= bound };
        for (i, cur) in input.iter().enumerate() {
            let prev = &input[(i + input.len() - 1) % input.len()];
            let cut = || {
                let t = (bound - prev[axis]) / (cur[axis] - prev[axis]);
                [prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])]
            };
            match (inside(prev), inside(cur)) {
                (true, true) => out.push(*cur),
                (true, false) => out.push(cut()),
                (false, true) => { out.push(cut()); out.push(*cur); }
                (false, false) => {}
            }
        }
    }
    out
}

fn cross(o: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 { (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]) }

pub fn is_convex(p: &[[f32; 2]]) -> bool {
    if p.len() < 3 { return false; }
    let (mut pos, mut neg) = (false, false);
    for i in 0..p.len() {
        let c = cross(p[i], p[(i + 1) % p.len()], p[(i + 2) % p.len()]);
        if c > 1e-4 { pos = true; } else if c < -1e-4 { neg = true; }
    }
    !(pos && neg)
}

pub fn clip_convex(poly: &[[f32; 2]], clip: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let area: f32 = (0..clip.len()).map(|i| { let (a, b) = (clip[i], clip[(i + 1) % clip.len()]); a[0] * b[1] - b[0] * a[1] }).sum();
    let mut out = poly.to_vec();
    for i in 0..clip.len() {
        let (a, b) = if area >= 0.0 { (clip[i], clip[(i + 1) % clip.len()]) } else { (clip[(i + 1) % clip.len()], clip[i]) };
        let input = std::mem::take(&mut out);
        let side = |p: [f32; 2]| cross(a, b, p);
        for (j, &cur) in input.iter().enumerate() {
            let prev = input[(j + input.len() - 1) % input.len()];
            let (sp, sc) = (side(prev), side(cur));
            let cut = || { let t = sp / (sp - sc); [prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])] };
            match (sp >= 0.0, sc >= 0.0) {
                (true, true) => out.push(cur),
                (true, false) => out.push(cut()),
                (false, true) => { out.push(cut()); out.push(cur); }
                (false, false) => {}
            }
        }
    }
    out
}

fn signed_area(p: &[[f32; 2]]) -> f32 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - b[0] * a[1] }).sum() }

fn inside(p: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let mut c = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) { c = !c; }
    }
    c
}

fn bounds(polys: &[Vec<[f32; 2]>]) -> Rect {
    polys.iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, p| [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])])
}

pub fn exclude(a: &[Vec<[f32; 2]>], b: &[Vec<[f32; 2]>]) -> Option<Vec<Vec<[f32; 2]>>> {
    let b: Vec<_> = b.iter().filter(|p| p.len() >= 3).cloned().collect();
    if b.is_empty() || intersect(bounds(a), bounds(&b)).is_none() { return Some(a.to_vec()); }
    let [outer] = a else { return None };
    if !b.iter().flatten().all(|&p| inside(p, outer)) { return None; }
    let sign = signed_area(outer).signum();
    let mut out = vec![outer.clone()];
    for mut hole in b {
        if signed_area(&hole).signum() == sign { hole.reverse(); }
        out.push(hole);
    }
    Some(out)
}

pub fn even_odd_fallback(a: &[Vec<[f32; 2]>], b: &[Vec<[f32; 2]>], keep_outside: bool) -> Vec<Vec<[f32; 2]>> {
    let ba = bounds(a);
    let mut out: Vec<_> = a.iter().filter(|p| p.len() >= 3).cloned().collect();
    out.extend(b.iter().filter(|p| p.len() >= 3 && (keep_outside || intersect(ba, bounds(std::slice::from_ref(*p))).is_some())).cloned());
    out
}

pub fn gradient_strip(stops: &[(f32, [f32; 4])], out: &mut [u8]) {
    let mut st = stops.to_vec();
    st.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = out.len() / 4;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let c = match st.iter().position(|s| s.0 >= t) {
            None => st.last().map_or([0.0; 4], |s| s.1),
            Some(0) => st[0].1,
            Some(k) => {
                let (a, b) = (st[k - 1], st[k]);
                let f = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 1.0 };
                std::array::from_fn(|j| a.1[j] + (b.1[j] - a.1[j]) * f)
            }
        };
        let a = c[3].clamp(0.0, 1.0);
        let q = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
        out[i * 4..i * 4 + 4].copy_from_slice(&[q(c[2]), q(c[1]), q(c[0]), (a * 255.0 + 0.5) as u8]);
    }
}

/// Time to the next tick of an even grid of `hz` ticks per second, in units of 100 ns (at least 1; 0 for nonsense).
pub fn until_next_tick_100ns(now: i64, freq: i64, hz: i64) -> i64 {
    if freq <= 0 || hz <= 0 || freq < hz { return 0; }
    let period = freq / hz;
    let left = period - now.rem_euclid(period);
    ((left as i128 * 10_000_000 + freq as i128 - 1) / freq as i128).max(1) as i64
}

pub fn hz_from(v: Option<&str>) -> Option<i64> { v?.trim().parse().ok().filter(|h| (30..=500).contains(h)) }

pub fn ease_out(from: f64, to: f64, elapsed_ms: u32, total_ms: u32) -> f64 {
    let t = (elapsed_ms as f64 / total_ms as f64).min(1.0);
    from + (to - from) * (1.0 - (1.0 - t).powi(3))
}

pub fn ellipse_bounds(e: [f32; 4], m: Option<&[f32; 6]>) -> Rect {
    let m = m.copied().unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let (cx, cy) = (e[0] * m[0] + e[1] * m[2] + m[4], e[0] * m[1] + e[1] * m[3] + m[5]);
    let hx = (m[0] * e[2]).hypot(m[2] * e[3]);
    let hy = (m[1] * e[2]).hypot(m[3] * e[3]);
    [cx - hx, cy - hy, cx + hx, cy + hy]
}

pub fn ellipse_contains(e: [f32; 4], m: Option<&[f32; 6]>, p: [f32; 2]) -> bool {
    let m = m.copied().unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let det = m[0] * m[3] - m[1] * m[2];
    if det == 0.0 || e[2] <= 0.0 || e[3] <= 0.0 { return false; }
    let (x, y) = (p[0] - m[4], p[1] - m[5]);
    let (u, v) = ((x * m[3] - y * m[2]) / det, (y * m[0] - x * m[1]) / det);
    let (dx, dy) = ((u - e[0]) / e[2], (v - e[1]) / e[3]);
    dx * dx + dy * dy <= 1.0
}

/// The clip rectangle as whole pixels inside a target of this size.
pub fn scissor(clip: Option<[f32; 4]>, w: u32, h: u32) -> [i32; 4] {
    let (w, h) = (w as i32, h as i32);
    let Some(c) = clip else { return [0, 0, w, h] };
    let (l, t) = ((c[0].round() as i32).clamp(0, w), (c[1].round() as i32).clamp(0, h));
    [l, t, (c[2].round() as i32).clamp(l, w), (c[3].round() as i32).clamp(t, h)]
}

/// Where a window goes when its scale (`old` to `new` DPI) or its screen changes. On the same screen it keeps its size to the eye. On
/// another one it takes the same part of the screen, at the same relative place: `part` is that screen's size over the old one's in the
/// desktop's units, as (number, of).
pub fn on_screen(r: [i32; 4], from: [i32; 4], to: [i32; 4], old: u32, new: u32, part: (i64, i64)) -> [i32; 4] {
    let ratio = |v: i32, n: i64, d: i64| (2 * v as i64 * n + d).div_euclid(2 * d) as i32;
    let len = |a: usize| ratio(r[a + 2] - r[a], new as i64 * part.0, old as i64 * part.1);
    if from == to { return [r[0], r[1], r[0] + len(0), r[1] + len(1)]; }
    let one = |a: usize| {
        let (whole, free) = (to[a + 2] - to[a], from[a + 2] - from[a] - (r[a + 2] - r[a]));
        let l = len(a).min(whole);
        let at = if free > 0 { ratio(r[a] - from[a], (whole - l) as i64, free as i64) } else { 0 };
        (to[a] + at.clamp(0, whole - l), l)
    };
    let (x, y) = (one(0), one(1));
    [x.0, y.0, x.0 + x.1, y.0 + y.1]
}

/// A screen's size over another's in the desktop's units (pixels / scale), by the side that is the tighter one; (1, 1) without the scales.
pub fn part_of(from: [i32; 4], from_scale: u32, to: [i32; 4], to_scale: u32) -> (i64, i64) {
    if from_scale == 0 || to_scale == 0 { return (1, 1); }
    let side = |a: usize| ((to[a + 2] - to[a]) as i64 * from_scale as i64, (from[a + 2] - from[a]) as i64 * to_scale as i64);
    let (w, h) = (side(0), side(1));
    if w.1 <= 0 || h.1 <= 0 || w.0 <= 0 || h.0 <= 0 { return (1, 1); }
    if w.0 * h.1 <= h.0 * w.1 { w } else { h }
}

/// Frames a second to draw at on a screen with this refresh rate: the rate itself, or an even part of it where it is very high.
pub fn rate_for(refresh: u32) -> u32 {
    if !(30..=1000).contains(&refresh) { return 60; }
    (1..).map(|n| refresh / n).find(|&f| f <= 165).unwrap()
}

/// The address of a cover ("/image/thumb/.../375x375bb.jpg") with a size half as big again (artwork.rs), or None for what is no cover
/// or a small one.
pub fn bigger_cover(path: &str, dpi: u32) -> Option<String> {
    let (dir, file) = path.rsplit_once('/').filter(|(d, _)| d.starts_with("/image/thumb/"))?;
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let a = digits(file);
    let rest = file.get(a..)?.strip_prefix('x')?;
    let b = digits(rest);
    let (w, h): (u32, u32) = (file[..a].parse().ok()?, rest[..b].parse().ok()?);
    if !rest.as_bytes().get(b)?.is_ascii_alphabetic() || h == 0 || h > w.checked_mul(4)? { return None; }
    Some(format!("{dir}/{}x{}{}", bigger(w, dpi)?, (3 * h).div_ceil(2), &rest[b..]))
}

/// Half as wide again, for widths of 200 to 700 units; None for the others, which stay.
pub fn bigger(w: u32, dpi: u32) -> Option<u32> { (200 * dpi..=700 * dpi).contains(&w.checked_mul(96)?).then(|| (3 * w).div_ceil(2)) }

/// The number in Wine's `return NtUserCallHwnd(hwnd, number)`; None when these bytes (22 of them) are something else.
pub fn call_hwnd_code(b: &[u8]) -> Option<u32> {
    // sub rsp,40 ; mov edx,number ; call [rip+x] ; cdqe, where the result has a sign ; add rsp,40 ; ret
    let end = [0x48, 0x83, 0xc4, 0x28, 0xc3];
    let same = b.len() >= 22 && b[..5] == [0x48, 0x83, 0xec, 0x28, 0xba] && b[9..11] == [0xff, 0x15] && (b[15..20] == end || b[15..17] == [0x48, 0x98] && b[17..22] == end);
    same.then(|| u32::from_le_bytes([b[5], b[6], b[7], b[8]]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn scissor_of_batches() {
        assert_eq!(super::scissor(None, 1908, 1156), [0, 0, 1908, 1156]);
        assert_eq!(super::scissor(Some([112.99999, 204.0, 1893.0, 1141.0]), 1908, 1156), [113, 204, 1893, 1141]);
        assert_eq!(super::scissor(Some([-20.0, -5.5, 4000.0, 50.4]), 1908, 1156), [0, 0, 1908, 50]);
        assert_eq!(super::scissor(Some([50.0, 60.0, 40.0, 10.0]), 100, 100), [50, 60, 50, 60]);
        assert_eq!(super::scissor(Some([300.0, 300.0, 400.0, 400.0]), 100, 100), [100, 100, 100, 100]);
        assert_eq!(super::scissor(Some([f32::MIN, f32::MIN, f32::MAX, f32::MAX]), 100, 80), [0, 0, 100, 80]);
    }
    #[test]
    fn ellipses() {
        use super::{ellipse_bounds as b, ellipse_contains as c};
        let e = [15.0, 14.5, 15.0, 14.5];
        assert!(c(e, None, [15.0, 14.5]) && c(e, None, [1.0, 14.5]) && !c(e, None, [1.0, 1.0]));
        let m = [2.0, 0.0, 0.0, 2.0, 100.0, 0.0];
        assert!(c(e, Some(&m), [130.0, 29.0]) && !c(e, Some(&m), [15.0, 14.5]));
        assert_eq!(b(e, None), [0.0, 0.0, 30.0, 29.0]);
        assert_eq!(b(e, Some(&m)), [100.0, 0.0, 160.0, 58.0]);
        assert_eq!(b([0.0, 0.0, 2.0, 1.0], Some(&[0.0, 1.0, -1.0, 0.0, 0.0, 0.0])), [-1.0, -2.0, 1.0, 2.0]);
    }

    #[test]
    fn even_odd() {
        let sq = |x: f32, y: f32, w: f32| vec![[x, y], [x + w, y], [x + w, y + w], [x, y + w]];
        let a = vec![sq(0.0, 0.0, 10.0)];
        let b = vec![sq(2.0, 2.0, 2.0), sq(50.0, 50.0, 2.0)];
        assert_eq!(super::even_odd_fallback(&a, &b, false).len(), 2);
        assert_eq!(super::even_odd_fallback(&a, &b, true).len(), 3);
    }
    use super::*;

    #[test]
    fn vblank_grid() {
        use super::until_next_tick_100ns as next;
        assert_eq!(next(0, 10_000_000, 60), 166_666);
        assert_eq!(next(166_665, 10_000_000, 60), 1);
        assert_eq!(next(0, 10_000_000, 240), 41_666);
        assert_eq!(next(16_000, 1_000_000, 60), 6_660);
        assert_eq!(next(i64::MAX - 5, 10_000_000, 240) > 0, true);
        assert_eq!(next(5, 0, 60), 0);
        assert_eq!(next(5, 10, 60), 0);
    }

    #[test]
    fn frame_rate_setting() {
        use super::hz_from;
        for v in [None, Some(""), Some("abc"), Some("0"), Some("-5"), Some("29"), Some("501")] { assert_eq!(hz_from(v), None, "{v:?}"); }
        for (v, hz) in [(" 240 ", 240), ("165", 165), ("30", 30), ("500", 500)] { assert_eq!(hz_from(Some(v)), Some(hz), "{v:?}"); }
    }

    #[test]
    fn easing() {
        use super::ease_out;
        assert_eq!(ease_out(10.0, 110.0, 0, 200), 10.0);
        assert_eq!(ease_out(10.0, 110.0, 100, 200), 97.5);
        assert_eq!(ease_out(10.0, 110.0, 200, 200), 110.0);
        assert_eq!(ease_out(10.0, 110.0, 900, 200), 110.0);
    }

    #[test]
    fn gradient() {
        let mut px = [0u8; 4 * 4];
        gradient_strip(&[(1.0, [0.0, 0.0, 1.0, 1.0]), (0.0, [1.0, 0.0, 0.0, 1.0])], &mut px);
        assert_eq!(&px[0..4], &[32, 0, 223, 255]);
        assert_eq!(&px[12..16], &[223, 0, 32, 255]);
        let mut px = [0u8; 4];
        gradient_strip(&[(0.0, [1.0, 1.0, 1.0, 0.5])], &mut px);
        assert_eq!(px, [128, 128, 128, 128]);
    }

    #[test]
    fn exclusion() {
        let sq = |x0: f32, y0: f32, x1: f32, y1: f32| vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let outer = vec![sq(0.0, 0.0, 10.0, 10.0)];
        let r = exclude(&outer, &[sq(1.0, 1.0, 9.0, 9.0)]).unwrap();
        assert_eq!(r.len(), 2);
        assert!(signed_area(&r[0]) * signed_area(&r[1]) < 0.0, "hole wound opposite");
        assert_eq!(exclude(&outer, &[sq(20.0, 20.0, 30.0, 30.0)]).unwrap(), outer);
        assert_eq!(exclude(&outer, &[sq(5.0, 5.0, 15.0, 15.0)]), None);
        assert_eq!(exclude(&outer, &[]).unwrap(), outer);
    }

    #[test]
    fn shadows() {
        let mut px = vec![0u8; 3 * 3 * 4];
        px[(1 * 3 + 1) * 4 + 3] = 255;
        let (o, w, h, pad) = super::shadow(&px, 3, 3, 1.0, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!((w, h, pad), (9, 9, 3));
        let a = |x: usize, y: usize| o[(y * w + x) * 4 + 3];
        assert!(a(4, 4) > a(5, 4) && a(5, 4) > a(6, 4) && a(4, 4) < 255);
        assert_eq!((a(3, 4), a(4, 3)), (a(5, 4), a(4, 5)));
        let total: u32 = o.chunks(4).map(|p| p[3] as u32).sum();
        assert!((240..=270).contains(&total), "{total}");
        assert_eq!(o[(4 * w + 4) * 4], 0);
        let (z, ..) = super::shadow(&vec![0u8; 16], 2, 2, 2.0, [1.0, 1.0, 1.0, 1.0]);
        assert!(z.iter().all(|&v| v == 0));
    }
    #[test]
    fn layer_clips() {
        let inf = [-f32::MAX, -f32::MAX, f32::MAX, f32::MAX];
        assert_eq!(super::layer_clip(inf, None, 1.0), [-1.0e7, -1.0e7, 1.0e7, 1.0e7]);
        assert_eq!(super::layer_clip(inf, Some([10.0, 20.0, 30.0, 40.0]), 1.0), [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(super::layer_clip([0.0, 0.0, 5.0, 5.0], Some([10.0, 10.0, 20.0, 20.0]), 1.0), [0.0; 4]);
        assert_eq!(super::layer_clip(inf, None, 0.0), [0.0; 4]);
    }
    #[test]
    fn intersections() {
        assert_eq!(intersect([0.0, 0.0, 10.0, 10.0], [5.0, 5.0, 20.0, 20.0]), Some([5.0, 5.0, 10.0, 10.0]));
        assert_eq!(intersect([0.0, 0.0, 10.0, 10.0], [10.0, 0.0, 20.0, 10.0]), None);
        assert_eq!(intersect([10.0, 10.0, 0.0, 0.0], [2.0, 2.0, 3.0, 3.0]), Some([2.0, 2.0, 3.0, 3.0]));
    }

    #[test]
    fn polygon_clip() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let c = clip_polygon(&square, [5.0, -5.0, 20.0, 5.0]);
        assert_eq!(c.len(), 4);
        for p in &c { assert!(p[0] >= 5.0 && p[0] <= 10.0 && p[1] >= 0.0 && p[1] <= 5.0, "{p:?}"); }
        assert!(clip_polygon(&square, [20.0, 20.0, 30.0, 30.0]).is_empty());
        let tri = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
        assert_eq!(clip_polygon(&tri, [-1.0, -1.0, 11.0, 11.0]).len(), 3);
    }

    #[test]
    fn convex_clip() {
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let window_cw = [[5.0, -5.0], [5.0, 5.0], [20.0, 5.0], [20.0, -5.0]];
        assert!(is_convex(&window_cw));
        let c = clip_convex(&square, &window_cw);
        assert_eq!(c.len(), 4);
        for p in &c { assert!(p[0] >= 5.0 - 1e-4 && p[0] <= 10.0 + 1e-4 && p[1] >= -1e-4 && p[1] <= 5.0 + 1e-4, "{p:?}"); }
        assert!(!is_convex(&[[0.0, 0.0], [10.0, 0.0], [5.0, 2.0], [10.0, 10.0], [0.0, 10.0]]));
        assert!(clip_convex(&square, &[[20.0, 20.0], [30.0, 20.0], [30.0, 30.0]]).is_empty());
    }

    #[test]
    fn transforms() {
        let m = [2.0, 0.0, 0.0, -1.0, 5.0, 100.0];
        assert_eq!(transform_rect([0.0, 0.0, 10.0, 10.0], Some(&m)), Some([5.0, 90.0, 25.0, 100.0]));
        assert_eq!(transform_rect([0.0, 0.0, 1.0, 1.0], Some(&[1.0, 0.5, 0.0, 1.0, 0.0, 0.0])), None);
        assert_eq!(transform_rect([3.0, 3.0, 1.0, 1.0], None), Some([1.0, 1.0, 3.0, 3.0]));
    }

    #[test]
    fn window_changes_screen() {
        let (big, small) = ([0, 0, 3840, 2160], [3840, 0, 5760, 1080]);
        let (there, back) = (part_of(big, 180, small, 120), part_of(small, 120, big, 180));
        assert_eq!((there.0 * 4, back.0 * 3), (there.1 * 3, back.1 * 4));   // 1920 of 2560 and the other way round
        assert_eq!(on_screen([300, 150, 1800, 1200], big, small, 144, 96, there), [3990, 75, 4740, 600]);
        assert_eq!(on_screen([3990, 75, 4740, 600], small, big, 96, 144, back), [300, 150, 1800, 1200]);
        assert_eq!(on_screen([-50, -20, 3840, 2160], big, small, 144, 96, there), [3840, 0, 5760, 1080]);   // larger than the screen
        assert_eq!(on_screen([3000, 1800, 3900, 2700], big, small, 144, 96, there), [5310, 630, 5760, 1080]);   // hangs over the edge
        assert_eq!(on_screen([0, 0, 100, 100], big, [-1920, -300, 0, 780], 144, 96, there), [-1920, -300, -1870, -250]);
        assert_eq!(on_screen([0, 0, 1500, 900], big, small, 144, 96, part_of(big, 0, small, 120)), [3840, 0, 4840, 600]);   // scales not known
        assert_eq!(part_of(big, 180, [0, 0, 1080, 1920], 120), (1080 * 180, 3840 * 120));   // a turned screen: its narrow side
    }

    #[test]
    fn rates() {
        for (screen, frames) in [(60, 60), (75, 75), (120, 120), (144, 144), (165, 165), (240, 120), (360, 120), (480, 160), (0, 60), (1, 60), (5000, 60)] {
            assert_eq!(rate_for(screen), frames, "{screen}");
        }
    }

    #[test] fn a_window_there_and_back() {
        let (big, small) = ([0, 0, 3840, 2160], [3840, 0, 5760, 1080]);
        // the scale is named before the screen, both ways
        let a = on_screen([0, 0, 2880, 1620], big, big, 144, 96, (1, 1));
        let b = on_screen(a, big, small, 96, 96, part_of(big, 180, small, 120));
        assert_eq!((a, b), ([0, 0, 1920, 1080], [3840, 0, 5280, 810]));
        let c = on_screen(b, small, small, 96, 144, (1, 1));
        assert_eq!((c, on_screen(c, small, big, 144, 144, part_of(small, 120, big, 180))), ([3840, 0, 6000, 1215], [0, 0, 2880, 1620]));
    }
    #[test] fn finds_the_number_of_the_call() {
        let mut b = [0x48, 0x83, 0xec, 0x28, 0xba, 6, 0, 0, 0, 0xff, 0x15, 0x19, 0x56, 0x0c, 0, 0x48, 0x98, 0x48, 0x83, 0xc4, 0x28, 0xc3];
        assert_eq!(call_hwnd_code(&b), Some(6));
        assert_eq!(call_hwnd_code(&b[..21]), None);
        assert_eq!(call_hwnd_code(&[&b[..15], &b[17..], &[0x90, 0x90]].concat()), Some(6));
        assert_eq!(call_hwnd_code(&[&b[..15], &b[17..21], &[0x90; 3]].concat()), None);
        b[9] = 0xe8;
        assert_eq!(call_hwnd_code(&b), None);
    }
    #[test]
    fn covers_grow_and_the_rest_stays() {
        let p = |f: &str| format!("/image/thumb/Music1/v4/ab/cd/x.jpg/{f}");
        let to = |f: &str, dpi| bigger_cover(&p(f), dpi).map(|s| s.rsplit('/').next().unwrap().to_string());
        assert_eq!(to("375x375bb.jpg", 144).as_deref(), Some("563x563bb.jpg"));
        assert_eq!(to("660x372sr.webp", 144).as_deref(), Some("990x558sr.webp"));
        assert_eq!(to("375x375SC.DN02.jpg?l=en-US", 144).as_deref(), Some("563x563SC.DN02.jpg?l=en-US"));
        assert_eq!(to("250x250sr.jpg", 96).as_deref(), Some("375x375sr.jpg"));
        for f in ["60x60bb.jpg", "150x150sr.jpg", "2400x999sr.jpg", "375x375", "375x0bb.jpg", "x375bb.jpg", "375bb.jpg", "99999999999x9bb.jpg", ""] { assert_eq!(to(f, 144), None, "{f}"); }
        assert_eq!(bigger_cover("/v1/catalog/375x375bb.jpg", 144), None);
        assert_eq!([0, 150, 299, 300, 375, 1050, 1051, u32::MAX].map(|w| bigger(w, 144)), [None, None, None, Some(450), Some(563), Some(1575), None, None]);
        assert_eq!(bigger_cover("375x375bb.jpg", 144), None);
    }
}
