//! The touchscreen: native compositor multi-touch first (no privileges needed),
//! with raw evdev as an optional legacy/explicit backend.
//!
//! `CompositorTouch` turns the window's `minifb::TouchEvent`s (Wayland `wl_touch` /
//! X11 XInput2) into per-finger contacts in window pixels. The compositor already
//! applies display rotation and delivers every finger to our own window, so this
//! works on SteamOS without sudo, group membership or ACLs surviving updates.
//!
//! `Touch` (raw evdev) is kept for `FM1_TOUCH=/dev/input/eventN` and diagnostics;
//! its nodes are `root:input 0660`, requiring a one-time `scripts/deck-touch-acl.sh`.

use minifb::TouchEvent;
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;

/// One finger, in the *screen's* pixels; the caller applies `fit::to_panel`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Contact {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

/// Per-finger contacts from the compositor's native touch protocol (Wayland
/// `wl_touch`, X11 XInput2). Coordinates are window pixels — the compositor has
/// already applied display rotation, and no `/dev/input` permission is needed.
#[derive(Default)]
pub struct CompositorTouch {
    down: Vec<Contact>,
    seen: bool,
}

impl CompositorTouch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed this frame's native touch events; returns the active contacts and
    /// whether any native touch event has ever been delivered to our window.
    pub fn poll<I: IntoIterator<Item = TouchEvent>>(
        &mut self,
        events: I,
    ) -> (&[Contact], bool) {
        for ev in events {
            self.seen = true;
            match ev {
                TouchEvent::Down { id, x, y } | TouchEvent::Motion { id, x, y } => {
                    if let Some(c) = self.down.iter_mut().find(|c| c.id == id) {
                        c.x = x;
                        c.y = y;
                    } else {
                        self.down.push(Contact { id, x, y });
                    }
                }
                TouchEvent::Up { id } => self.down.retain(|c| c.id != id),
                TouchEvent::Cancel => self.down.clear(),
            }
        }
        (&self.down, self.seen)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Range {
    min: i32,
    max: i32,
}
impl Range {
    fn span(&self) -> i32 {
        (self.max - self.min).max(1)
    }
}

/// The kernel's `input_event` (64-bit Linux: two 64-bit time fields, then type/code/value).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Ev {
    tv: [i64; 2],
    pub t: u16,
    pub c: u16,
    pub v: i32,
}

impl Ev {
    /// 24 bytes, little-endian, on 64-bit Linux.
    fn from_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < std::mem::size_of::<Self>() {
            return None;
        }
        let tv = [
            i64::from_le_bytes(b[0..8].try_into().ok()?),
            i64::from_le_bytes(b[8..16].try_into().ok()?),
        ];
        Some(Ev {
            tv,
            t: u16::from_le_bytes(b[16..18].try_into().ok()?),
            c: u16::from_le_bytes(b[18..20].try_into().ok()?),
            v: i32::from_le_bytes(b[20..24].try_into().ok()?),
        })
    }
}

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const SYN_REPORT: u16 = 0;
const SYN_MT_REPORT: u16 = 1;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const BTN_TOUCH: u16 = 0x14a;
const ABS_MT_SLOT: u16 = 0x2f;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const ABS_MT_TRACKING_ID: u16 = 0x39;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Slot {
    id: i32,
    active: bool,
    x: i32,
    y: i32,
}

/// The pure half: one device's MT state, fed event by event. No I/O, so it is testable.
#[derive(Clone, Debug, Default)]
pub struct Mt {
    type_a: bool,
    cur: usize,
    slots: Vec<Slot>,
    staged: Option<(i32, i32)>,
    out: Vec<Contact>,
}

impl Mt {
    fn feed(&mut self, e: &Ev) {
        match e.t {
            EV_ABS => {
                if self.type_a {
                    // MT Type A: one contact at a time, closed by SYN_MT_REPORT
                    match e.c {
                        ABS_X | ABS_MT_POSITION_X => {
                            let y = self.staged.map(|(_, y)| y).unwrap_or(0);
                            self.staged = Some((e.v, y));
                        }
                        ABS_Y | ABS_MT_POSITION_Y => {
                            let x = self.staged.map(|(x, _)| x).unwrap_or(0);
                            self.staged = Some((x, e.v));
                        }
                        _ => {}
                    }
                } else {
                    // MT Type B: ABS_MT_SLOT picks the slot, ABS_MT_TRACKING_ID starts and ends it
                    match e.c {
                        ABS_MT_SLOT => self.cur = e.v.max(0) as usize,
                        ABS_MT_POSITION_X => self.slot().x = e.v,
                        ABS_MT_POSITION_Y => self.slot().y = e.v,
                        ABS_MT_TRACKING_ID => {
                            let s = self.slot();
                            s.id = e.v;
                            s.active = e.v >= 0;
                        }
                        _ => {}
                    }
                }
            }
            EV_KEY => {
                if e.c == BTN_TOUCH && self.type_a {
                    // a single-touch device's press state
                    self.staged = Some((self.staged.map(|(x, _)| x).unwrap_or(0), 0));
                }
            }
            EV_SYN => {
                if self.type_a && e.c == SYN_MT_REPORT {
                    if let Some((x, y)) = self.staged.take() {
                        self.out = vec![Contact {
                            id: 0,
                            x: x as f32,
                            y: y as f32,
                        }];
                    } else {
                        self.out.clear();
                    }
                }
                if e.c == SYN_REPORT {
                    self.publish();
                }
            }
            _ => {}
        }
    }

    fn slot(&mut self) -> &mut Slot {
        if self.cur >= self.slots.len() {
            self.slots.resize(self.cur + 1, Slot::default());
        }
        &mut self.slots[self.cur]
    }

    fn publish(&mut self) {
        if self.type_a {
            return; // Type A already emitted its contact on SYN_MT_REPORT
        }
        // Type B: the active slots, ids from the hardware's tracking ids
        self.out = self
            .slots
            .iter()
            .filter(|s| s.active)
            .map(|s| Contact {
                id: s.id,
                x: s.x as f32,
                y: s.y as f32,
            })
            .collect();
    }

    /// Active contacts in the device's own units (Type A: synthetic id 0, Type B: the
    /// hardware's tracking ids).
    fn contacts(&self) -> &[Contact] {
        &self.out
    }
}

/// The raw device's units to the screen's pixels, through the rotation that puts a portrait
/// panel landscape. `rot` is 0/90/180/270 counter-clockwise.
fn to_screen(c: &Contact, rx: &Range, ry: &Range, rot: u8, sw: f32, sh: f32) -> (f32, f32) {
    let u = ((c.x - rx.min as f32) / rx.span() as f32).clamp(0.0, 1.0);
    let v = ((c.y - ry.min as f32) / ry.span() as f32).clamp(0.0, 1.0);
    let (a, b) = match rot {
        0 => (u, v),
        90 => (v, 1.0 - u),
        180 => (1.0 - u, 1.0 - v),
        _ => (1.0 - v, u), // 270
    };
    (a * sw, b * sh)
}

pub struct Touch {
    files: Vec<File>,
    carry: Vec<Vec<u8>>,
    mts: Vec<Mt>,
    rx: Range,
    ry: Range,
    rot: u8,
    note: String,
}

impl Touch {
    /// Open a raw evdev direct-touch MT node. Opt-in: by default the compositor's
    /// native multi-touch is used instead (no permissions, survives OS updates).
    /// `FM1_TOUCH=off` disables touch, `FM1_TOUCH=evdev` scans the nodes,
    /// `FM1_TOUCH=/dev/input/eventN` opens that exact node.
    pub fn new() -> Option<Self> {
        let env = std::env::var_os("FM1_TOUCH");
        match env.as_deref() {
            Some(v) if v == "off" || v.is_empty() => return None,
            None => return None, // default: compositor path
            _ => {}
        }
        let mut note = String::new();
        let mut names: Vec<String> = Vec::new();
        if let Some(p) = env {
            let p = p.to_string_lossy().into_owned();
            if p == "evdev" || p == "1" || p == "auto" {
                // fall through to the scan below
            } else {
                names.push(p);
            }
        }
        if names.is_empty() {
            // the direct-touch (properties bit 1) nodes that also do multitouch (abs bit 53)
            if let Ok(dir) = std::fs::read_dir("/sys/class/input") {
                for e in dir.flatten() {
                    let name = e.file_name();
                    if !name.to_string_lossy().starts_with("event") {
                        continue;
                    }
                    let d = e.path().join("device");
                    let props = std::fs::read_to_string(d.join("properties")).unwrap_or_default();
                    let caps =
                        std::fs::read_to_string(d.join("capabilities/abs")).unwrap_or_default();
                    let direct = props.trim().parse::<u64>().unwrap_or(0) & (1 << 1) != 0;
                    let mt = caps.trim().parse::<u64>().unwrap_or(0) & (1 << 53) != 0;
                    if direct && mt {
                        names.push(name.to_string_lossy().into_owned());
                    }
                }
            }
        }
        let mut files = Vec::new();
        let mut mts = Vec::new();
        let mut rx = Range { min: 0, max: 4095 };
        let mut ry = Range { min: 0, max: 4095 };
        for n in &names {
            let p = Path::new("/dev/input").join(n);
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(0o4000 /*O_NONBLOCK*/)
                .open(&p)
            {
                Ok(f) => {
                    note.push_str(&format!("touch: reading {p}\n", p = p.display()));
                    if files.is_empty() {
                        rx = abs_range(f.as_raw_fd(), ABS_MT_POSITION_X).unwrap_or(rx);
                        ry = abs_range(f.as_raw_fd(), ABS_MT_POSITION_Y).unwrap_or(ry);
                        // MT Type B only when the device can hold a slot at a time
                        let type_b = abs_cap(f.as_raw_fd()) & (1 << ABS_MT_SLOT as u32) != 0;
                        mts.push(Mt {
                            type_a: !type_b,
                            ..Default::default()
                        });
                    } else {
                        mts.push(Mt::default());
                    }
                    files.push(f);
                }
                Err(e) => {
                    note.push_str(&format!(
                        "touch: {p} cannot be read ({e}); one-time grant: \
                         sudo setfacl -m u:$USER:rw {n}, or sudo usermod -aG input $USER \
                         (log in again) — or scripts/deck-touch-acl.sh\n",
                        p = p.display()
                    ));
                }
            }
        }
        if files.is_empty() {
            return None;
        }
        // auto-rotation: a portrait device (taller than wide) in front of a landscape window
        let rot = match std::env::var("FM1_TOUCH_ROT")
            .ok()
            .and_then(|v| v.parse::<u8>().ok())
        {
            Some(r) => (r / 90) * 90,
            None => {
                if ry.span() > rx.span() {
                    note.push_str("touch: axes look portrait: auto-rotated 90 (FM1_TOUCH_ROT=0/180/270 to correct)\n");
                    90
                } else {
                    0
                }
            }
        };
        let n = files.len();
        Some(Self {
            files,
            carry: (0..n).map(|_| Vec::new()).collect(),
            mts,
            rx,
            ry,
            rot,
            note,
        })
    }

    /// What was learned about the device, for stderr.
    pub fn note(&self) -> &str {
        &self.note
    }

    /// One non-blocking read round: every active finger, in the screen's pixels offset by
    /// `(ox, oy)` (the window's position).
    pub fn poll(&mut self, sw: f32, sh: f32, ox: f32, oy: f32) -> Vec<Contact> {
        let mut out = Vec::new();
        for (i, f) in self.files.iter_mut().enumerate() {
            let mut buf = [0u8; 8192];
            loop {
                match f.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        self.carry[i].extend_from_slice(&buf[..n]);
                        let data = std::mem::take(&mut self.carry[i]);
                        for chunk in data.chunks_exact(std::mem::size_of::<Ev>()) {
                            if let Some(e) = Ev::from_bytes(chunk) {
                                self.mts[i].feed(&e);
                            }
                        }
                        let rem = data.len() % std::mem::size_of::<Ev>();
                        self.carry[i] = data[data.len() - rem..].to_vec();
                        if n < buf.len() {
                            break;
                        }
                    }
                }
            }
            if i > 0 {
                continue; // the mapping (ranges, rotation) is the first device's
            }
            for c in self.mts[i].contacts() {
                let (x, y) = to_screen(c, &self.rx, &self.ry, self.rot, sw, sh);
                out.push(Contact {
                    id: c.id,
                    x: x - ox,
                    y: y - oy,
                });
            }
        }
        out
    }
}

/// `EVIOCGABS(code)`: the axis' range, when the node may be read.
fn abs_range(fd: i32, code: u16) -> Option<Range> {
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct AbsInfo {
        value: i32,
        min: i32,
        max: i32,
        fuzz: i32,
        flat: i32,
        resolution: i32,
    }
    extern "C" {
        fn ioctl(fd: i32, req: u64, ptr: *mut std::ffi::c_void) -> i32;
    }
    const fn ioc_read(size: u64, nr: u64) -> u64 {
        (1u64 << 31) | (size << 16) | (0x45u64 << 8) | nr // direction READ, type 'E'
    }
    let req = ioc_read(24, 0x40 + code as u64);
    let mut a = AbsInfo::default();
    let ok = unsafe { ioctl(fd, req, &mut a as *mut AbsInfo as *mut std::ffi::c_void) };
    if ok == 0 && a.max > a.min {
        Some(Range {
            min: a.min,
            max: a.max,
        })
    } else {
        None
    }
}

/// `EVIOCGBIT(EV_ABS, 32 bytes)`: the device's ABS capability mask.
fn abs_cap(fd: i32) -> u128 {
    extern "C" {
        fn ioctl(fd: i32, req: u64, ptr: *mut std::ffi::c_void) -> i32;
    }
    let req = (3u64 << 30) | (32u64 << 16) | (0x45u64 << 8) | (0x30 + EV_ABS as u64); // RW
    let mut bits = [0u8; 32];
    let ok = unsafe { ioctl(fd, req, &mut bits as *mut [u8; 32] as *mut std::ffi::c_void) };
    if ok != 0 {
        return 0;
    }
    let lo = u64::from_le_bytes(bits[0..8].try_into().ok().unwrap_or_default());
    let hi = u64::from_le_bytes(bits[8..16].try_into().ok().unwrap_or_default());
    (lo as u128) | ((hi as u128) << 64)
}

/// A short, human-readable diagnostic: what was found, what it reports, and where touches land.
/// By default exercises the compositor path (no sudo); `FM1_TOUCH=evdev` or a node path
/// probes raw evdev instead.
pub fn probe() {
    use minifb::{Key, Window, WindowOptions};
    use std::time::{Duration, Instant};

    let raw_requested = std::env::var_os("FM1_TOUCH").is_some();
    if !raw_requested {
        const BW: usize = 960;
        const BH: usize = 540;
        let mut win = match Window::new(
            "FM-1 touch probe — touch the screen",
            BW,
            BH,
            WindowOptions {
                scale_mode: minifb::ScaleMode::Stretch,
                ..WindowOptions::default()
            },
        ) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("touch probe: cannot open a window: {e}");
                return;
            }
        };
        eprintln!(
            "touch probe: compositor native multi-touch (no sudo needed), seat touch={}; touch the window, Esc stops",
            win.has_touch()
        );
        let mut buf = vec![0x00203040u32; BW * BH];
        let mut dots: Vec<(f32, f32, f32)> = Vec::new();
        let mut quiet = Instant::now();
        let mut events = 0usize;
        while win.is_open() && !win.is_key_down(Key::Escape) {
            let evs = win.get_touch_events();
            if !evs.is_empty() {
                events += evs.len();
                for e in evs {
                    match e {
                        TouchEvent::Down { id, x, y } | TouchEvent::Motion { id, x, y } => {
                            if let Some(d) = dots.iter_mut().find(|d| d.0 == id as f32) {
                                d.1 = x;
                                d.2 = y;
                            } else {
                                dots.push((id as f32, x, y));
                            }
                        }
                        TouchEvent::Up { id } => dots.retain(|d| d.0 != id as f32),
                        TouchEvent::Cancel => dots.clear(),
                    }
                    eprintln!("touch: {e:?}");
                }
                quiet = Instant::now();
            } else if quiet.elapsed() > Duration::from_secs(3) {
                quiet = Instant::now();
                eprintln!("touch probe: waiting… (events so far: {events})");
            }
            buf.fill(0x00203040);
            let (ww, wh) = win.get_size();
            for &(_, x, y) in &dots {
                let cx = (x * BW as f32 / ww.max(1) as f32) as usize;
                let cy = (y * BH as f32 / wh.max(1) as f32) as usize;
                for dy in 0..20usize {
                    for dx in 0..20usize {
                        let (px, py) = (cx.saturating_add(dx), cy.saturating_add(dy));
                        if px < BW && py < BH {
                            buf[py * BW + px] = 0x000040ff;
                        }
                    }
                }
            }
            let _ = win.update_with_buffer(&buf, BW, BH);
            std::thread::sleep(Duration::from_millis(16));
        }
        if events == 0 {
            eprintln!("touch: no compositor touch events reached this window");
            eprintln!("  (try FM1_TOUCH=evdev for a raw /dev/input probe, which may need sudo)");
        }
        return;
    }

    let screen = crate::fit::screen().unwrap_or((1280, 800));
    let mut t = match Touch::new() {
        Some(t) => t,
        None => {
            eprintln!("touch: no readable direct-touch multitouch node; nothing to probe");
            eprintln!("  (grant: sudo setfacl -m u:$USER:rw /dev/input/event7, or scripts/deck-touch-acl.sh)");
            return;
        }
    };
    eprint!("{}", t.note());
    eprintln!(
        "touch probe: touch the screen ({}x{} screen px); Ctrl-C stops",
        screen.0, screen.1
    );
    let mut quiet = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let c = t.poll(screen.0 as f32, screen.1 as f32, 0.0, 0.0);
        if !c.is_empty() || quiet.elapsed() > Duration::from_millis(2000) {
            quiet = Instant::now();
            for f in &c {
                eprintln!("touch: finger id {} at screen {:.0} {:.0}", f.id, f.x, f.y);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(t: u16, c: u16, v: i32) -> Ev {
        Ev {
            tv: [0, 0],
            t,
            c,
            v,
        }
    }

    #[test]
    fn compositor_touch_tracks_each_finger_independently() {
        let mut c = CompositorTouch::new();
        let (contacts, seen) = c.poll([
            TouchEvent::Down { id: 7, x: 100.0, y: 200.0 },
            TouchEvent::Down { id: 9, x: 300.0, y: 400.0 },
        ]);
        assert!(seen);
        assert_eq!(contacts.len(), 2);
        let (contacts, _) = c.poll([TouchEvent::Motion { id: 7, x: 120.0, y: 210.0 }]);
        assert_eq!(contacts, &[
            Contact { id: 7, x: 120.0, y: 210.0 },
            Contact { id: 9, x: 300.0, y: 400.0 },
        ]);
        let (contacts, _) = c.poll([TouchEvent::Up { id: 7 }]);
        assert_eq!(contacts, &[Contact { id: 9, x: 300.0, y: 400.0 }]);
        let (contacts, _) = c.poll([TouchEvent::Cancel]);
        assert!(contacts.is_empty());
    }

    #[test]
    fn the_event_record_is_24_bytes_on_64_bit() {
        assert_eq!(
            std::mem::size_of::<Ev>(),
            24,
            "the kernel's input_event is 24 bytes on 64-bit Linux"
        );
    }

    #[test]
    fn the_event_record_round_trips_from_bytes() {
        let e = Ev {
            tv: [1234567890, 42],
            t: EV_ABS,
            c: ABS_MT_POSITION_X,
            v: 512,
        };
        let b = unsafe {
            std::slice::from_raw_parts(&e as *const Ev as *const u8, std::mem::size_of::<Ev>())
        };
        assert_eq!(Ev::from_bytes(b), Some(e));
        assert_eq!(
            Ev::from_bytes(&b[..12]),
            None,
            "a half record is not a record"
        );
    }

    #[test]
    fn mt_type_b_two_fingers_move_and_lift_independently() {
        let mut m = Mt {
            type_a: false,
            ..Default::default()
        };
        // finger 1 on slot 0
        m.feed(&ev(EV_ABS, ABS_MT_SLOT, 0));
        m.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, 7));
        m.feed(&ev(EV_ABS, ABS_MT_POSITION_X, 100));
        m.feed(&ev(EV_ABS, ABS_MT_POSITION_Y, 200));
        m.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert_eq!(
            m.contacts(),
            &[Contact {
                id: 7,
                x: 100.0,
                y: 200.0
            }]
        );
        // finger 2 on slot 1 while finger 1 stays
        m.feed(&ev(EV_ABS, ABS_MT_SLOT, 1));
        m.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, 9));
        m.feed(&ev(EV_ABS, ABS_MT_POSITION_X, 300));
        m.feed(&ev(EV_ABS, ABS_MT_POSITION_Y, 400));
        m.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert_eq!(
            m.contacts(),
            &[
                Contact {
                    id: 7,
                    x: 100.0,
                    y: 200.0
                },
                Contact {
                    id: 9,
                    x: 300.0,
                    y: 400.0
                }
            ]
        );
        // finger 1 lifts
        m.feed(&ev(EV_ABS, ABS_MT_SLOT, 0));
        m.feed(&ev(EV_ABS, ABS_MT_TRACKING_ID, -1));
        m.feed(&ev(EV_SYN, SYN_REPORT, 0));
        assert_eq!(
            m.contacts(),
            &[Contact {
                id: 9,
                x: 300.0,
                y: 400.0
            }]
        );
    }

    #[test]
    fn mt_type_a_contacts_close_on_mt_report() {
        let mut m = Mt {
            type_a: true,
            ..Default::default()
        };
        m.feed(&ev(EV_ABS, ABS_X, 10));
        m.feed(&ev(EV_ABS, ABS_Y, 20));
        m.feed(&ev(EV_SYN, SYN_MT_REPORT, 0));
        assert_eq!(
            m.contacts(),
            &[Contact {
                id: 0,
                x: 10.0,
                y: 20.0
            }]
        );
        // lift: no more staged contact
        m.feed(&ev(EV_SYN, SYN_MT_REPORT, 0));
        assert!(m.contacts().is_empty());
    }

    #[test]
    fn the_rotation_puts_a_portrait_device_on_a_landscape_screen() {
        // portrait device: short axis = x (0..799), long axis = y (0..1279). The screen is the
        // other way: long = x (0..1279), short = y (0..799). A 90° rotation swaps them (no mirror).
        let rx = Range { min: 0, max: 799 }; // the short axis
        let ry = Range { min: 0, max: 1279 }; // the long axis
                                              // no rotation: the device's own axes land straight on the screen
        let (x, y) = to_screen(
            &Contact {
                id: 0,
                x: 799.0,
                y: 1279.0,
            },
            &rx,
            &ry,
            0,
            1280.0,
            800.0,
        );
        assert!(
            (x - 1280.0).abs() < 2.0 && (y - 800.0).abs() < 2.0,
            "unrotated corner: {x},{y}"
        );
        // rotated: the device's long axis (its y) now runs along the screen's long axis (X).
        // its top edge (y=0) is the screen's left edge; its left edge (x=0) is the screen's bottom.
        let (x, y) = to_screen(
            &Contact {
                id: 0,
                x: 0.0,
                y: 0.0,
            },
            &rx,
            &ry,
            90,
            1280.0,
            800.0,
        );
        assert!(
            (x - 0.0).abs() < 2.0 && (y - 800.0).abs() < 2.0,
            "rotated top-left: {x},{y}"
        );
        let (x, y) = to_screen(
            &Contact {
                id: 0,
                x: 0.0,
                y: 1279.0,
            },
            &rx,
            &ry,
            90,
            1280.0,
            800.0,
        );
        assert!(
            (x - 1280.0).abs() < 2.0 && (y - 800.0).abs() < 2.0,
            "rotated bottom-left: {x},{y}"
        );
    }

    #[test]
    fn clamped_out_of_range_axes_stay_on_the_screen() {
        let rx = Range { min: 0, max: 100 };
        let ry = Range { min: 0, max: 100 };
        let c = Contact {
            id: 0,
            x: 999.0,
            y: -5.0,
        };
        let (x, y) = to_screen(&c, &rx, &ry, 0, 1280.0, 800.0);
        assert!((0.0..=1280.0).contains(&x) && (0.0..=800.0).contains(&y));
    }
}
