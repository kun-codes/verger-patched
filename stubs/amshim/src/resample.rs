//! A picture in another size, by a cubic filter (Catmull-Rom) that is widened when the picture gets smaller, so that every pixel counts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alpha { None, Straight, Multiplied }

/// For each of `out` places: the first pixel that counts, and the weights of it and the next ones (their sum is 1).
fn weights(from: usize, out: usize) -> Vec<(usize, Vec<f32>)> {
    let ratio = from as f64 / out as f64;
    let wide = ratio.max(1.0);
    let cubic = |x: f64| match x.abs() { x if x < 1.0 => (1.5 * x - 2.5) * x * x + 1.0, x if x < 2.0 => ((2.5 - 0.5 * x) * x - 4.0) * x + 2.0, _ => 0.0 };
    (0..out).map(|i| {
        let mid = (i as f64 + 0.5) * ratio - 0.5;
        let a = (mid - 2.0 * wide).ceil().max(0.0) as usize;
        let b = ((mid + 2.0 * wide).floor() as usize).min(from - 1);
        let w: Vec<f64> = (a..=b).map(|k| cubic((k as f64 - mid) / wide)).collect();
        let sum: f64 = w.iter().sum();
        (a, w.iter().map(|v| (v / sum) as f32).collect())
    }).collect()
}

/// `src` holds `size.0` x `size.1` pixels of N bytes, rows `stride` bytes apart; the result has no gaps between rows. With an alpha, it is
/// the last of the N bytes.
pub fn resize<const N: usize>(src: &[u8], stride: usize, size: (usize, usize), out: (usize, usize), alpha: Alpha) -> Vec<u8> {
    let (columns, rows) = (weights(size.0, out.0), weights(size.1, out.1));
    let mut mid = vec![[0f32; N]; out.0 * size.1];   // the new width, still the old height
    let mut line = vec![[0f32; N]; size.0];
    for (y, to) in mid.chunks_exact_mut(out.0).enumerate() {
        for (p, s) in line.iter_mut().zip(src[y * stride..].chunks_exact(N)) {
            for c in 0..N { p[c] = s[c] as f32; }
            if alpha == Alpha::Straight { for c in 0..N - 1 { p[c] *= p[N - 1] / 255.0; } }
        }
        for (t, (a, w)) in to.iter_mut().zip(&columns) {
            for (p, w) in line[*a..].iter().zip(w) { for c in 0..N { t[c] += p[c] * w; } }
        }
    }
    let mut res = vec![0u8; out.0 * out.1 * N];
    let mut sum = vec![[0f32; N]; out.0];
    for (to, (a, w)) in res.chunks_exact_mut(out.0 * N).zip(&rows) {
        sum.fill([0.0; N]);
        for (k, w) in w.iter().enumerate() {
            for (s, p) in sum.iter_mut().zip(&mid[(a + k) * out.0..]) { for c in 0..N { s[c] += p[c] * w; } }
        }
        for (t, s) in to.chunks_exact_mut(N).zip(&sum) {
            let (top, by) = match alpha { Alpha::None => (255.0, 1.0), Alpha::Multiplied => (s[N - 1].clamp(0.0, 255.0), 1.0), Alpha::Straight => (255.0, 255.0 / s[N - 1].max(0.5)) };
            for c in 0..N { t[c] = (s[c] * by).clamp(0.0, top).round() as u8; }
            if alpha != Alpha::None { t[N - 1] = s[N - 1].clamp(0.0, 255.0).round() as u8; }
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_counts() {
        // black and white columns: a filter gives grey in the middle, dropping pixels gives black and white again
        let src: Vec<u8> = (0..563 * 40).flat_map(|i| [if i % 563 % 2 == 0 { 100u8 } else { 200 }; 3]).collect();
        let r = resize::<3>(&src, 563 * 3, (563, 40), (260, 20), Alpha::None);
        assert_eq!(r.len(), 260 * 20 * 3);
        assert!(r[30..750].iter().all(|v| (140..=160).contains(v)), "{:?}", &r[..60]);
    }

    #[test]
    fn even_colour_stays_and_edges_do_not_move() {
        for (from, out) in [((7, 5), (3, 2)), ((3, 2), (7, 5)), ((1, 1), (4, 4)), ((9, 9), (1, 1)), ((375, 10), (520, 14))] {
            let src = [10u8, 90, 250].repeat(from.0 * from.1);
            assert_eq!(resize::<3>(&src, from.0 * 3, from, out, Alpha::None), [10u8, 90, 250].repeat(out.0 * out.1));
        }
        let src: Vec<u8> = (0..400).map(|i| if i < 200 { 0 } else { 255 }).collect();
        let r = resize::<1>(&src, 400, (400, 1), (100, 1), Alpha::None);
        assert!(r[..47].iter().all(|&v| v < 12) && r[53..].iter().all(|&v| v > 243) && r[49] < 128 && r[50] > 127, "{r:?}");
    }

    #[test]
    fn rows_with_gaps() {
        let mut src = vec![77u8; 8 * 4];
        for y in 0..4 { src[y * 8..y * 8 + 6].fill(20); }
        assert!(resize::<3>(&src, 8, (2, 4), (4, 2), Alpha::None).iter().all(|&v| v == 20));
        assert!(resize::<3>(&src[..30], 8, (2, 4), (1, 3), Alpha::None).iter().all(|&v| v == 20), "the last row may end early");
    }

    #[test]
    fn transparent_pixels_give_no_colour() {
        // red next to invisible green
        let src: Vec<u8> = (0..64).flat_map(|i| if i % 8 < 4 { [0, 0, 255, 255] } else { [0, 255, 0, 0] }).collect();
        for p in resize::<4>(&src, 32, (8, 8), (5, 5), Alpha::Straight).chunks(4) { assert!(p[1] == 0 && (p[3] < 8 || p[2] > 250), "{p:?}"); }
        let src: Vec<u8> = (0..64).flat_map(|i| if i % 8 < 4 { [60, 60, 120, 120] } else { [0; 4] }).collect();
        for p in resize::<4>(&src, 32, (8, 8), (5, 5), Alpha::Multiplied).chunks(4) { assert!(p[2] <= p[3] && p[0] <= p[3], "{p:?}"); }
    }
}
