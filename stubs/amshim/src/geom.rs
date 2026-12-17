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

pub fn until_next_tick(now: i64, freq: i64, hz: i64) -> u32 {
    if freq <= 0 || hz <= 0 { return 0; }
    let period = freq / hz;
    let left = period - now.rem_euclid(period);
    ((left * 1000 + freq - 1) / freq).max(1) as u32
}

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
        assert_eq!(until_next_tick(0, 1_000_000, 60), 17);
        assert_eq!(until_next_tick(16_000, 1_000_000, 60), 1);
        assert_eq!(until_next_tick(5, 0, 60), 0);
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
}
