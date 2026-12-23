//! The window at a size that fits the screen, sharp at any display scaling.
//!
//! Windows stretches a program that does not say it handles display scaling: at 150 % the
//! 1280 × 820 panel became a blurry 1920 × 1230 window, taller than a 1920 × 1200 screen. So the
//! process says it is DPI aware, the window opens as large as the scaling asks but no larger
//! than the screen's work area, can be resized, and the panel is scaled into it here (smoothly,
//! keeping its shape, with bars at the sides if needed). The mouse is mapped back to the panel.

/// Before any window: draw at the screen's own pixels (Windows); nothing elsewhere.
pub fn dpi_aware() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
            fn SetProcessDPIAware() -> i32;
        }
        const PER_MONITOR_AWARE_V2: isize = -4;
        unsafe {
            if SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2) == 0 {
                SetProcessDPIAware();
            }
        }
    }
}

/// The work area (the screen without the taskbar) as left, top, width, height in pixels, and
/// the display scaling (1.0 = 100 %).
#[cfg(windows)]
fn work_area() -> Option<(i32, i32, i32, i32, f32)> {
    #[repr(C)]
    struct Rect {
        l: i32,
        t: i32,
        r: i32,
        b: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, out: *mut Rect, ini: u32) -> i32;
        fn GetDpiForSystem() -> u32;
    }
    const SPI_GETWORKAREA: u32 = 0x30;
    let mut r = Rect {
        l: 0,
        t: 0,
        r: 0,
        b: 0,
    };
    unsafe {
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r, 0) == 0 || r.r <= r.l || r.b <= r.t {
            return None;
        }
        let dpi = GetDpiForSystem();
        let scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        Some((r.l, r.t, r.r - r.l, r.b - r.t, scale))
    }
}

#[cfg(not(windows))]
fn linux_screen() -> Option<(i32, i32)> {
    // Explicit override: FM1_SCREEN=1280x800
    if let Ok(s) = std::env::var("FM1_SCREEN") {
        let mut it = s.trim().split(|c| c == 'x' || c == 'X' || c == ',');
        if let (Some(w), Some(h)) = (it.next(), it.next()) {
            if let (Ok(w), Ok(h)) = (w.trim().parse::<i32>(), h.trim().parse::<i32>()) {
                if w > 0 && h > 0 {
                    return Some((w, h));
                }
            }
        }
    }
    if let Ok(s) = std::fs::read_to_string("/sys/class/graphics/fb0/virtual_size") {
        let mut it = s.trim().split(',');
        if let (Some(w), Some(h)) = (it.next(), it.next()) {
            if let (Ok(mut w), Ok(mut h)) = (w.parse::<i32>(), h.parse::<i32>()) {
                if w > 0 && h > 0 {
                    // Steam Deck panel may report portrait (800x1280); actual display is landscape.
                    if w < h {
                        std::mem::swap(&mut w, &mut h);
                    }
                    return Some((w, h));
                }
            }
        }
    }
    None
}

/// The screen the window opens on, landscape (the Deck's panel reports itself turned sideways).
#[cfg(not(windows))]
pub fn screen() -> Option<(i32, i32)> {
    linux_screen()
}

/// Where the window opens: its inner size, and its position (or none: the system's choice).
/// `zoom`: the user's own size (--zoom), else the display scaling; never past the work area.
/// `decorated`: leave room for the frame and the title bar, which are outside the inner size.
pub fn start(
    w: usize,
    h: usize,
    zoom: Option<f32>,
    decorated: bool,
) -> ((usize, usize), Option<(isize, isize)>) {
    let env_zoom = std::env::var("FM1_ZOOM")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| *v > 0.1);
    let zoom = zoom.or(env_zoom);
    #[cfg(windows)]
    if let Some((x, y, aw, ah, scale)) = work_area() {
        // room for the frame and the title bar, when the window has them
        let (fw, fh) = if decorated {
            ((16.0 * scale) as i32, (40.0 * scale) as i32)
        } else {
            (0, 0)
        };
        let fit = ((aw - fw) as f32 / w as f32).min((ah - fh) as f32 / h as f32);
        let s = zoom.unwrap_or(scale).min(fit).max(0.25);
        let (ww, wh) = (
            (w as f32 * s).round() as usize,
            (h as f32 * s).round() as usize,
        );
        let px = x + (aw - ww as i32 - fw).max(0) / 2;
        let py = y + (ah - wh as i32 - fh).max(0) / 2;
        return ((ww, wh), Some((px as isize, py as isize)));
    }
    #[cfg(not(windows))]
    {
        if let Some((sw, sh)) = linux_screen() {
            // A window with a frame needs room for it; a borderless one is the whole screen. Either
            // way the panel is scaled into the window by `Fit`, so it is never cut off.
            let (mw, mh) = if decorated { (24.0, 64.0) } else { (0.0, 0.0) };
            let avail_w = (sw as f32 - mw).max(320.0);
            let avail_h = (sh as f32 - mh).max(240.0);
            let s = zoom
                .unwrap_or_else(|| (avail_w / w as f32).min(avail_h / h as f32))
                .min((sw as f32 / w as f32).min(sh as f32 / h as f32))
                .max(0.25);
            let ww = ((w as f32 * s).round() as usize)
                .min(sw.max(1) as usize)
                .max(1);
            let wh = ((h as f32 * s).round() as usize)
                .min(sh.max(1) as usize)
                .max(1);
            return ((ww, wh), Some((0, 0)));
        }
    }
    let s = zoom.unwrap_or(1.0).max(0.25);
    (
        (
            (w as f32 * s).round() as usize,
            (h as f32 * s).round() as usize,
        ),
        None,
    )
}

pub fn fullscreen_default() -> bool {
    match std::env::var("FM1_FULLSCREEN") {
        Ok(v) => matches!(v.as_str(), "1" | "true" | "yes" | "on"),
        Err(_) => false,
    }
}

/// The panel (w × h) scaled into a window of any size: keeps its shape, centred.
pub struct Fit {
    w: usize,
    h: usize,
    ww: usize,
    wh: usize,
    s: f32,
    ox: usize,
    oy: usize,
    out: Vec<u32>,
    // per window column / row: the panel's pixel to the left / above and the weight of the next
    cols: Vec<(u32, u32)>,
    rows: Vec<(u32, u32)>,
}

impl Fit {
    pub fn new(w: usize, h: usize) -> Fit {
        Fit {
            w,
            h,
            ww: 0,
            wh: 0,
            s: 1.0,
            ox: 0,
            oy: 0,
            out: Vec::new(),
            cols: Vec::new(),
            rows: Vec::new(),
        }
    }

    fn layout(&mut self, ww: usize, wh: usize) {
        if (ww, wh) == (self.ww, self.wh) {
            return;
        }
        let (ww, wh) = (ww.max(1), wh.max(1));
        self.ww = ww;
        self.wh = wh;
        self.s = (ww as f32 / self.w as f32).min(wh as f32 / self.h as f32);
        let (iw, ih) = (
            ((self.w as f32 * self.s) as usize).clamp(1, ww),
            ((self.h as f32 * self.s) as usize).clamp(1, wh),
        );
        self.ox = (ww - iw) / 2;
        self.oy = (wh - ih) / 2;
        self.out = vec![0; ww * wh];
        let map = |n: usize, src: usize| -> Vec<(u32, u32)> {
            (0..n)
                .map(|i| {
                    let f = ((i as f32 + 0.5) * src as f32 / n as f32 - 0.5)
                        .clamp(0.0, (src - 1) as f32);
                    let i0 = (f as usize).min(src - 1);
                    (i0 as u32, ((f - i0 as f32) * 256.0) as u32)
                })
                .collect()
        };
        self.cols = map(iw, self.w);
        self.rows = map(ih, self.h);
    }

    /// The window's pixels for this frame of the panel. At the panel's own size, the panel.
    pub fn frame<'a>(
        &'a mut self,
        src: &'a [u32],
        ww: usize,
        wh: usize,
    ) -> (&'a [u32], usize, usize) {
        if (ww, wh) == (self.w, self.h) || ww == 0 || wh == 0 {
            // (1:1: the mouse needs no mapping either)
            self.ww = self.w;
            self.wh = self.h;
            return (src, self.w, self.h);
        }
        self.layout(ww, wh);
        let (w, h) = (self.w, self.h);
        let lerp = |a: u32, b: u32, t: u32| -> u32 {
            let mut o = 0;
            for sh in [0, 8, 16] {
                let (x, y) = ((a >> sh) & 0xff, (b >> sh) & 0xff);
                o |= ((x * (256 - t) + y * t) >> 8) << sh;
            }
            o
        };
        for (j, &(y0, fy)) in self.rows.iter().enumerate() {
            let y0 = y0 as usize;
            let y1 = (y0 + 1).min(h - 1);
            let (r0, r1) = (&src[y0 * w..y0 * w + w], &src[y1 * w..y1 * w + w]);
            let line = &mut self.out[(self.oy + j) * self.ww + self.ox..];
            for (i, &(x0, fx)) in self.cols.iter().enumerate() {
                let x0 = x0 as usize;
                let x1 = (x0 + 1).min(w - 1);
                let top = lerp(r0[x0], r0[x1], fx);
                let bot = lerp(r1[x0], r1[x1], fx);
                line[i] = lerp(top, bot, fy);
            }
        }
        (&self.out, self.ww, self.wh)
    }

    /// A mouse position in the window to the panel's coordinates.
    pub fn to_panel(&self, x: f32, y: f32) -> (f32, f32) {
        if self.ww == 0 || (self.ww, self.wh) == (self.w, self.h) {
            return (x, y);
        }
        (
            ((x - self.ox as f32) / self.s).clamp(0.0, self.w as f32 - 1.0),
            ((y - self.oy as f32) / self.s).clamp(0.0, self.h as f32 - 1.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_window_gets_the_whole_panel_and_not_a_piece_of_it() {
        // the Deck: a 1280x820 panel in a window the size of its screen
        let mut f = Fit::new(1280, 820);
        let src: Vec<u32> = (0..1280 * 820).map(|i| i as u32).collect();
        let (out, w, h) = f.frame(&src, 1280, 800);
        assert_eq!(
            (w, h),
            (1280, 800),
            "the window's own size: minifb drops what is past it"
        );
        assert_eq!(out.len(), 1280 * 800);
        // the panel's bottom edge is inside the frame, not cut off
        let (_, _, s, _, oy) = (f.w, f.h, f.s, f.ox, f.oy);
        assert!(s < 1.0 && (820.0 * s) <= 800.0, "scaled to fit: {s}");
        assert_eq!(oy, 0);
    }

    #[test]
    fn the_pointer_maps_back_to_where_it_touched() {
        let mut f = Fit::new(1280, 820);
        let src = vec![0u32; 1280 * 820];
        f.frame(&src, 1000, 700);
        let (px, py) = f.to_panel(500.0, 350.0); // the middle of the window
        assert!(
            (px - 640.0).abs() < 2.0 && (py - 410.0).abs() < 2.0,
            "the middle: {px},{py}"
        );
        let (px, py) = f.to_panel(0.0, 0.0);
        assert!(
            px >= 0.0 && py >= 0.0,
            "the corner is on the panel: {px},{py}"
        );
        let (px, py) = f.to_panel(999.0, 699.0);
        assert!(
            px < 1280.0 && py < 820.0,
            "the far corner is on the panel: {px},{py}"
        );
    }

    #[test]
    fn a_window_of_the_panel_size_is_drawn_one_to_one() {
        let mut f = Fit::new(1280, 820);
        let src: Vec<u32> = (0..1280 * 820).map(|i| i as u32).collect();
        let (out, w, h) = f.frame(&src, 1280, 820);
        assert_eq!((w, h), (1280, 820));
        assert_eq!(&out[..4], &src[..4]);
        assert_eq!(f.to_panel(7.0, 9.0), (7.0, 9.0));
    }
}
