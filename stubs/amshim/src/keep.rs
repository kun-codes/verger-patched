//! The size of a window while the desktop changes its scale or its screen. The desktop says so in several messages, in any order and with
//! steps in between that do not last (the other screen named for a moment, one scale after another). A size reckoned from step to step
//! would add up every such detour; so the size that the window is meant to have is kept for each screen, in the desktop's units
//! (pixels / scale), and every step is reckoned from that.
const FULL: u32 = 120;   // 100 %

struct Home { screen: [i32; 2], scale: u32, wish: [f64; 2] }
/// `put`: the pixels it was given last. A window that has others by now got them from the user or the program: those count from then on.
pub struct Kept { homes: Vec<Home>, first: [f64; 2], put: [i32; 2] }

fn units(px: [i32; 2], scale: u32) -> [f64; 2] { px.map(|v| v as f64 * FULL as f64 / scale as f64) }
fn pixels(u: [f64; 2], scale: u32) -> [i32; 2] { u.map(|v| (v * scale as f64 / FULL as f64).round() as i32) }

impl Kept {
    pub fn new(now: [i32; 2], scale: u32) -> Self { Kept { homes: Vec::new(), first: units(now, scale), put: now } }
    /// Is `now` the size it was given here?
    pub fn ours(&self, now: [i32; 2]) -> bool { now == self.put }
    /// For a window whose size the desktop decides at the moment: that one is not its own.
    pub fn put(&self) -> [i32; 2] { self.put }
    /// The desktop shows the window, now `now` pixels at `old`, at `scale` on a screen of `screen` pixels, whose own scale is `own` (0: not
    /// known) and which leaves `room` for windows. The pixels it is to have. The two scales differ as long as the desktop has not named
    /// both: then the window keeps its size to the eye.
    /// On another screen it takes the same part of it. Back on one it knows, it has its size from there.
    pub fn step(&mut self, now: [i32; 2], old: u32, scale: u32, own: u32, screen: [i32; 2], room: [i32; 2]) -> [i32; 2] {
        if now != self.put {
            let is = units(now, old);
            if let Some(mut h) = self.homes.pop() { h.wish = is; self.homes = vec![h]; } else { self.first = is; }
        }
        let settled = own != 0 && screen[0] > 0 && screen[1] > 0 && own.abs_diff(scale) <= 1;
        let wish = if !settled {
            // Before it has a screen, nothing is known that a new size could be reckoned from.
            let Some(h) = self.homes.last() else { self.put = now; return now };
            h.wish
        } else {
            if let Some(i) = self.homes.iter().position(|h| h.screen == screen) { let mut h = self.homes.remove(i); h.scale = own; self.homes.push(h); }
            else {
                let wish = match self.homes.last() {
                    Some(h) => {
                        let (a, b) = (units(h.screen, h.scale), units(screen, own));
                        let part = (b[0] / a[0]).min(b[1] / a[1]);
                        h.wish.map(|v| v * part)
                    }
                    // The size it opens with. The desktop has put it in the middle; one that would fill the screen keeps its pixels.
                    None => { let p = pixels(self.first, scale); if p[0] >= room[0] || p[1] >= room[1] { units(now, scale) } else { self.first } }
                };
                self.homes.push(Home { screen, scale: own, wish });
            }
            self.homes.last().unwrap().wish
        };
        let p = pixels(wish, scale);
        self.put = if settled { fitting(p, room) } else { p };
        self.put
    }
}

/// Never as large as the screen: Wine takes such a window for a full-screen one. Then nine tenths of it.
pub fn fitting(p: [i32; 2], room: [i32; 2]) -> [i32; 2] {
    if p[0] >= room[0] && p[1] >= room[1] { room.map(|v| v * 9 / 10) } else { [p[0].min(room[0]), p[1].min(room[1])] }
}

/// Where a window of `size` goes that was at `r`: the same place on the same screen, the same relative place on another one. On Wayland
/// nobody sees it, but Wine must find the window on the right screen and must not find that it covers it.
pub fn place(r: [i32; 4], from: [i32; 4], to: [i32; 4], size: [i32; 2]) -> [i32; 4] {
    let at = |a: usize| {
        let (whole, was) = (to[a + 2] - to[a], r[a + 2] - r[a]);
        let (free, left) = ((from[a + 2] - from[a] - was) as i64, (whole - size[a]).max(0));
        if from == to { return if size[a] > was { r[a].min(to[a] + left).max(to[a].min(r[a])) } else { r[a] }; }
        to[a] + if free > 0 { ((r[a] - from[a]) as i64 * left as i64 / free) as i32 } else { 0 }.clamp(0, left)
    };
    let (x, y) = (at(0), at(1));
    let n = [x, y, x + size[0], y + size[1]];
    if crate::geom::covers(&n, &to) { [to[0] + 1, to[1] + 1, to[0] + 1 + size[0], to[1] + 1 + size[1]] } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BIG: [i32; 2] = [3840, 2160];
    const HP: [i32; 2] = [1920, 1080];
    /// The messages in turn (scale, the screen's own scale, the screen); the size in units after each.
    fn run(k: &mut Kept, now: &mut [i32; 2], old: &mut u32, list: &[(u32, u32, [i32; 2])]) -> Vec<[i32; 2]> {
        list.iter().map(|&(scale, own, s)| { *now = k.step(*now, *old, scale, own, s, s); *old = scale; units(*now, scale).map(|v| v.round() as i32) }).collect()
    }
    fn opened(at: u32) -> (Kept, [i32; 2], u32) {   // 2880x1620 pixels at Wine's 150 %, on the 4K screen
        let (mut now, mut old) = ([2880, 1620], 180);
        let mut k = Kept::new(now, old);
        run(&mut k, &mut now, &mut old, &[(at, 0, [0, 0]), (at, at, BIG)]);
        (k, now, old)
    }
    #[test] fn opens_inside_the_screen() {
        assert_eq!(opened(180).1, [2880, 1620]);
        assert_eq!(opened(210).1, [3360, 1890]);   // 1920 of 2194 units
        assert_eq!(opened(240).1, [2880, 1620]);   // 1440 of 1920, where the desktop has put it
        let (mut k, mut now, mut old) = (Kept::new([2880, 1620], 180), [2880, 1620], 180);
        assert_eq!(run(&mut k, &mut now, &mut old, &[(120, 0, [0, 0]), (120, 120, HP)]).last(), Some(&[1728, 972]));
    }
    #[test] fn there_and_back_in_any_order() {
        for at in [180, 210, 240] {
            let (mut k, mut now, mut old) = opened(at);
            let (start, u) = (now, units(now, at).map(|v| v.round() as i32));
            for _ in 0..20 {
                run(&mut k, &mut now, &mut old, &[(120, at, BIG), (120, 120, HP), (at, 120, HP), (at, at, BIG)]);
                assert_eq!(now, start);
                run(&mut k, &mut now, &mut old, &[(at, 120, HP), (120, 120, HP), (120, at, BIG), (at, at, BIG)]);
                assert_eq!(now, start);
            }
            let hp = run(&mut k, &mut now, &mut old, &[(120, 120, HP)])[0];
            assert!((hp[0] * 3840 * 120 / at as i32 - u[0] * 1920).abs() < 4000, "{at}: {u:?} {hp:?}");   // the same part of the screen
        }
    }
    #[test] fn the_other_screen_named_for_a_moment() {   // as the desktop did when the 4K screen went from 200 to 150 %
        let (mut k, mut now, mut old) = opened(240);
        let l = run(&mut k, &mut now, &mut old, &[(240, 120, HP), (180, 120, HP), (180, 180, BIG)]);
        assert_eq!(l, [[1440, 810]; 3]);
        let l = run(&mut k, &mut now, &mut old, &[(120, 120, HP), (240, 120, HP), (240, 240, BIG)]);
        assert_eq!(l[2], [1440, 810]);
    }
    #[test] fn many_scales_in_turn() {
        let (mut k, mut now, mut old) = opened(180);
        for s in [210, 240, 360, 120, 300, 150, 100, 270] { run(&mut k, &mut now, &mut old, &[(s, s, BIG)]); assert!(now[0] < BIG[0] && now[1] < BIG[1]); }
        assert_eq!(run(&mut k, &mut now, &mut old, &[(180, 180, BIG)]), [[1920, 1080]]);   // cut at 300 %, and back
    }
    #[test] fn a_size_by_the_user_counts() {
        let (mut k, mut now, mut old) = opened(240);
        run(&mut k, &mut now, &mut old, &[(120, 120, HP)]);
        now = [1200, 700];
        assert!(!k.ours(now));
        assert_eq!(run(&mut k, &mut now, &mut old, &[(240, 120, HP), (240, 240, BIG)]), [[1200, 700]; 2]);
    }
    #[test] fn places() {
        let (big, small) = ([0, 0, 3840, 2160], [3840, 0, 5760, 1080]);
        assert_eq!(place([1, 1, 3457, 1945], big, small, [1728, 972]), [3840, 0, 5568, 972]);
        assert_eq!(place([300, 150, 1800, 1200], big, small, [750, 525]), [3990, 75, 4740, 600]);
        assert_eq!(place([100, 50, 1100, 750], big, big, [1500, 1050]), [100, 50, 1600, 1100]);
        assert_eq!(place([-50, -20, 3000, 2000], big, big, [1500, 1000]), [-50, -20, 1450, 980]);
        assert_eq!(place([3840, 0, 5760, 1080], small, small, [3840, 2160])[..2], [3841, 1]);
        assert_eq!(place([3000, 1800, 3900, 2100], big, big, [1200, 900]), [2640, 1260, 3840, 2160]);
    }
}
