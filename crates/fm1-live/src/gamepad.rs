//! Steam Deck / gamepad input via Linux joystick API (/dev/input/js*).
//! No libudev dependency. On non-Linux builds this module is not compiled.
//!
//! Controls (as requested):
//! - LB / RB: cycle selected LEFT knob (SELECT, PRESETS, ALGORITHM)
//! - Left stick left/right: rotate selected LEFT knob
//! - L2 / R2 (triggers): cycle selected RIGHT knob (KNOB1..KNOB4)
//! - Right stick left/right: rotate selected RIGHT knob
//! - D-pad: extra knob nudge (up/down = selected right knob, left/right = selected left knob)
//! - A=PLAY, B=REC, X=SAVE, Y=HOME, Back=prev firmware, Start=firmware menu, L3=fine/normal speed, R3=theme

use fm1_soc::Action;
use std::os::unix::fs::OpenOptionsExt;
use std::time::Instant;

pub enum PadEvent {
    Action(Action),
    /// Request switching firmware by relative offset in catalog (-1/1).
    Firmware(i32),
    /// Start button: toggle the on-screen firmware menu.
    Menu,
    Note(String),
    NextTheme,
}

pub struct Pad {
    inner: Option<LinuxJs>,
    last: Instant,
    fine: bool,
    acc: [f32; 2], // [left, right]
    left_sel: usize,
    right_sel: usize,
    prev_l2: bool,
    prev_r2: bool,
    dead: f32,
    speed: f32,
    fine_speed: f32,
    /// FM1_PAD_ABSOLUTE=1: stick X maps directly to the selected knob's rotation
    absolute_mode: bool,
    /// Last emitted absolute target (in encoder clicks) for each panel ENCS index
    abs_target: [i32; 7],
}

/// The stick's dead zone (0..1) and knob-clicks-per-second at full deflection. Tunable without a
/// rebuild: `FM1_PAD_DEAD=0.5 FM1_PAD_SPEED=3 FM1_PAD_FINE=1` (read at start, not per frame).
fn pad_tuning() -> (f32, f32, f32) {
    let f = |name: &str, d: f32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| *v > 0.0 && *v < 100.0)
            .unwrap_or(d)
    };
    (
        f("FM1_PAD_DEAD", 0.42),
        f("FM1_PAD_SPEED", 4.0),
        f("FM1_PAD_FINE", 1.2),
    )
}

fn dz(v: f32, dead: f32) -> f32 {
    let a = v.abs();
    if a < dead {
        0.0
    } else {
        let n = (a - dead) / (1.0 - dead);
        // cubic: very gentle near center, only fast at strong deflection
        v.signum() * n * n * n
    }
}

// The knobs the sticks turn, by the matrix encoder id that Action::Enc wants (ENCS[i].1), and
// their panel ENCS index that the on-screen highlight needs (i in ENCS[i]) — the two differ.
const LEFT_KNOBS: &[(u8, &str, usize)] =
    &[(0, "SELECT", 0), (6, "PRESETS", 1), (1, "ALGORITHM", 2)];
const RIGHT_KNOBS: &[(u8, &str, usize)] = &[
    (2, "KNOB1", 3),
    (3, "KNOB2", 4),
    (4, "KNOB3", 5),
    (5, "KNOB4", 6),
];

impl Pad {
    pub fn new() -> Option<Self> {
        let inner = LinuxJs::open_any();
        if inner.is_none() {
            return None;
        }
        Some(Self {
            inner,
            last: Instant::now(),
            fine: false,
            acc: [0.0; 2],
            left_sel: 0,
            right_sel: 0,
            prev_l2: false,
            prev_r2: false,
            dead: pad_tuning().0,
            speed: pad_tuning().1,
            fine_speed: pad_tuning().2,
            // FM1_PAD_ABSOLUTE=1: stick position maps directly to knob position
            absolute_mode: std::env::var("FM1_PAD_ABSOLUTE").map(|v| v == "1").unwrap_or(false),
            abs_target: [0; 7],
        })
    }

    /// Print raw joystick button/axis events for `secs` seconds so a Deck user can
    /// report exactly what a button (e.g. R3) delivers, even under Steam Input.
    pub fn probe(secs: u64) {
        let Some(mut js) = LinuxJs::open_any() else {
            eprintln!("pad-probe: no /dev/input/js0 or js1 found");
            return;
        };
        eprintln!(
            "pad-probe: {:?} layout ({} buttons, {:?}); press R3, L3, Start, Back for {secs}s…",
            js.layout, js.nbuttons, js.name
        );
        let until = Instant::now() + std::time::Duration::from_secs(secs);
        while Instant::now() < until {
            for e in js.drain() {
                if e.is_button() && e.value != 0 {
                    eprintln!("pad-probe: button {} value {}", e.number, e.value);
                } else if e.is_axis() && e.value.abs() > 16000 {
                    eprintln!("pad-probe: axis {} value {}", e.number, e.value);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        eprintln!("pad-probe: done");
    }

    /// The panel index of the knob the left stick turns, to mark it on screen.
    pub fn selected_left_enc(&self) -> usize {
        LEFT_KNOBS[self.left_sel].2
    }
    /// The panel index of the knob the right stick turns, to mark it on screen.
    pub fn selected_right_enc(&self) -> usize {
        RIGHT_KNOBS[self.right_sel].2
    }

    pub fn poll(&mut self, out: &mut Vec<PadEvent>) {
        let (events, axes, rate, layout) = {
            let Some(js) = self.inner.as_mut() else {
                return;
            };
            let layout = js.layout;
            let events = js.drain();
            let now = Instant::now();
            let dt = now.duration_since(self.last).as_secs_f32().min(0.05);
            self.last = now;
            // speed = knob-clicks per second at full deflection (gentle; R3 toggles fine)
            let speed = if self.fine {
                self.fine_speed
            } else {
                self.speed
            };
            let lx = dz(js.axis(0), self.dead); // left stick X: rotate selected left knob
            let rx = dz(js.axis(3), self.dead); // right stick X: rotate selected right knob
                                                // triggers as axes (common): 2=L2,5=R2 range -1..1
            let l2a = ((js.axis(2) + 1.0) * 0.5).clamp(0.0, 1.0);
            let r2a = ((js.axis(5) + 1.0) * 0.5).clamp(0.0, 1.0);
            (events, [lx, rx, l2a, r2a], speed * dt, layout)
        };
        for e in events {
            self.on_linux_event(e, layout, out);
        }
        let [lx, rx, l2a, r2a] = axes;

        // Trigger-as-axis edge for knob selection (threshold)
        let l2 = l2a > 0.55;
        let r2 = r2a > 0.55;
        if l2 && !self.prev_l2 {
            self.cycle_right(-1, out);
        }
        if r2 && !self.prev_r2 {
            self.cycle_right(1, out);
        }
        self.prev_l2 = l2;
        self.prev_r2 = r2;

        // Left stick X controls selected left knob (rotate left/right)
        let (left_enc, _, _) = LEFT_KNOBS[self.left_sel];
        self.emit_turn(0, lx, left_enc, rate, out);
        // Right stick X controls selected right knob
        let (right_enc, _, _) = RIGHT_KNOBS[self.right_sel];
        self.emit_turn(1, rx, right_enc, rate, out);
    }

    fn emit_turn(&mut self, slot: usize, val: f32, enc: u8, rate: f32, out: &mut Vec<PadEvent>) {
        // In absolute mode the stick's position maps directly to the selected knob's
        // rotation: center = neutral, right = positive clicks, left = negative clicks.
        // Emit the difference from the last target so the encoder accumulates smoothly.
        if self.absolute_mode {
            let panel_idx = if slot == 0 {
                self.selected_left_enc()
            } else {
                self.selected_right_enc()
            };
            let target = (val * 48.0).round() as i32;
            let delta = target - self.abs_target[panel_idx];
            if delta != 0 {
                self.abs_target[panel_idx] = target;
                out.push(PadEvent::Action(Action::Enc { enc, clicks: delta }));
            }
            return;
        }
        self.acc[slot] += val * rate;
        let clicks = self.acc[slot].trunc() as i32;
        if clicks != 0 {
            self.acc[slot] -= clicks as f32;
            out.push(PadEvent::Action(Action::Enc { enc, clicks }));
        }
    }

    fn cycle_left(&mut self, delta: i32, out: &mut Vec<PadEvent>) {
        let n = LEFT_KNOBS.len() as i32;
        self.left_sel = ((self.left_sel as i32 + delta).rem_euclid(n)) as usize;
        out.push(PadEvent::Note(format!(
            "left knob: {}",
            LEFT_KNOBS[self.left_sel].1
        )));
    }

    fn cycle_right(&mut self, delta: i32, out: &mut Vec<PadEvent>) {
        let n = RIGHT_KNOBS.len() as i32;
        self.right_sel = ((self.right_sel as i32 + delta).rem_euclid(n)) as usize;
        out.push(PadEvent::Note(format!(
            "right knob: {}",
            RIGHT_KNOBS[self.right_sel].1
        )));
    }

    fn on_linux_event(&mut self, e: JsEvent, layout: Layout, out: &mut Vec<PadEvent>) {
        let key = |id: u8, down: bool| PadEvent::Action(Action::Key { id, down });
        if e.is_button() {
            let down = e.value != 0;
            match button_at(layout, e.number) {
                PadButton::A => out.push(key(12, down)),  // PLAY (or boot in menu)
                PadButton::B => out.push(key(13, down)),  // REC (or close menu)
                PadButton::X => out.push(key(9, down)),   // SAVE (or favorite in menu)
                PadButton::Y => out.push(key(8, down)),   // HOME (or remove in menu)
                PadButton::Lb => {
                    if down {
                        self.cycle_left(-1, out);
                    }
                }
                PadButton::Rb => {
                    if down {
                        self.cycle_left(1, out);
                    }
                }
                PadButton::L2 => {
                    if down {
                        self.cycle_right(-1, out);
                    }
                } // button fallback (triggers are usually axes 2/5)
                PadButton::R2 => {
                    if down {
                        self.cycle_right(1, out);
                    }
                }
                PadButton::Select => {
                    if down {
                        out.push(PadEvent::Firmware(-1));
                    }
                } // prev firmware / close menu
                PadButton::Start => {
                    if down {
                        out.push(PadEvent::Menu);
                    }
                } // toggle firmware menu
                PadButton::L3 => {
                    if down {
                        self.fine = !self.fine;
                        let mode = if self.fine { "FINE" } else { "NORMAL" };
                        out.push(PadEvent::Note(format!("speed: {mode}")));
                    }
                }
                PadButton::R3 => {
                    if down {
                        out.push(PadEvent::NextTheme);
                    }
                } // cycle panel theme
                PadButton::Ignore => {}
            }
        } else if e.is_axis() {
            // D-pad hat: nudge selected knob
            if e.number == 6 {
                if e.value < -16000 {
                    let (enc, _, _) = LEFT_KNOBS[self.left_sel];
                    out.push(PadEvent::Action(Action::Enc { enc, clicks: -1 }));
                } else if e.value > 16000 {
                    let (enc, _, _) = LEFT_KNOBS[self.left_sel];
                    out.push(PadEvent::Action(Action::Enc { enc, clicks: 1 }));
                }
            } else if e.number == 7 {
                if e.value < -16000 {
                    let (enc, _, _) = RIGHT_KNOBS[self.right_sel];
                    out.push(PadEvent::Action(Action::Enc { enc, clicks: 1 }));
                } else if e.value > 16000 {
                    let (enc, _, _) = RIGHT_KNOBS[self.right_sel];
                    out.push(PadEvent::Action(Action::Enc { enc, clicks: -1 }));
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct JsEvent {
    value: i16,
    etype: u8,
    number: u8,
}
impl JsEvent {
    fn is_button(&self) -> bool {
        (self.etype & 0x01) != 0
    }
    fn is_axis(&self) -> bool {
        (self.etype & 0x02) != 0
    }
}

/// Linux `/dev/input/js*` button numbering differs between two common layouts:
/// - `Sdl`: Steam Input / SDL / generic 12-button gamepad — triggers on buttons 6/7,
///   Select 8, Start 9, L3 10, R3 11.
/// - `Xpad`: the Deck's built-in inputplumber "Microsoft X-Box 360 pad" (11 buttons,
///   triggers on axes 2/5) — Select 6, Start 7, Mode 8, L3 9, R3 10.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    Sdl,
    Xpad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PadButton {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    L2,
    R2,
    Select,
    Start,
    L3,
    R3,
    Ignore,
}

fn button_at(layout: Layout, n: u8) -> PadButton {
    match layout {
        Layout::Sdl => match n {
            0 => PadButton::A,
            1 => PadButton::B,
            2 => PadButton::X,
            3 => PadButton::Y,
            4 => PadButton::Lb,
            5 => PadButton::Rb,
            6 => PadButton::L2,
            7 => PadButton::R2,
            8 => PadButton::Select,
            9 => PadButton::Start,
            10 => PadButton::L3,
            11 => PadButton::R3,
            _ => PadButton::Ignore,
        },
        Layout::Xpad => match n {
            0 => PadButton::A,
            1 => PadButton::B,
            2 => PadButton::X,
            3 => PadButton::Y,
            4 => PadButton::Lb,
            5 => PadButton::Rb,
            6 => PadButton::Select,
            7 => PadButton::Start,
            8 => PadButton::Ignore, // Mode / Guide
            9 => PadButton::L3,
            10 => PadButton::R3,
            _ => PadButton::Ignore,
        },
    }
}

const JSIOCGBUTTONS: usize = 0x8001_6a12; // _IOR('j', 0x12, u8)
const JSIOCGNAME: usize = 0x8000_6a13 | (128 << 16); // _IOC(_IOC_READ, 'j', 0x13, 128)

#[cfg(target_os = "linux")]
extern "C" {
    fn ioctl(fd: i32, request: usize, ...) -> i32;
}

fn detect_layout(fd: i32, path: &str) -> (Layout, u8, String) {
    let mut nbuttons: u8 = 12;
    let buttons_ok = unsafe { ioctl(fd, JSIOCGBUTTONS, &mut nbuttons as *mut u8) } == 0;
    let mut name_buf = [0u8; 128];
    let name_ok = unsafe { ioctl(fd, JSIOCGNAME, name_buf.as_mut_ptr()) } == 0;
    let end = name_buf.iter().position(|&b| b == 0).unwrap_or(name_buf.len());
    let name = if name_ok && end > 0 {
        String::from_utf8_lossy(&name_buf[..end]).into_owned()
    } else {
        // uinput js devices may not implement JSIOCGNAME; sysfs always has it.
        let p = std::path::Path::new(path).file_name().unwrap_or_default();
        std::fs::read_to_string(format!("/sys/class/input/{}/device/name", p.display()))
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    let lower = name.to_ascii_lowercase();
    // The Deck's inputplumber virtual pad has exactly 11 buttons (no L2/R2 buttons;
    // triggers are axes 2/5), Select=6, Start=7, Mode=8, L3=9, R3=10.
    let xpad = (buttons_ok && nbuttons == 11)
        || lower.contains("x-box 360")
        || lower.contains("xbox 360");
    (
        if xpad { Layout::Xpad } else { Layout::Sdl },
        if buttons_ok { nbuttons } else { 0 },
        name,
    )
}

struct LinuxJs {
    file: std::fs::File,
    axes: Vec<i16>,
    layout: Layout,
    nbuttons: u8,
    name: String,
}
impl LinuxJs {
    fn open_any() -> Option<Self> {
        use std::os::fd::AsRawFd;
        for path in ["/dev/input/js0", "/dev/input/js1"] {
            let f = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc_o_nonblock())
                .open(path);
            if let Ok(file) = f {
                let (layout, nbuttons, name) = detect_layout(file.as_raw_fd(), path);
                eprintln!(
                    "gamepad: opened {path} ({nbuttons} buttons, {layout:?} layout, {name:?})"
                );
                return Some(Self {
                    file,
                    axes: vec![0; 16],
                    layout,
                    nbuttons,
                    name,
                });
            }
        }
        None
    }
    fn drain(&mut self) -> Vec<JsEvent> {
        use std::io::Read;
        let mut out = Vec::new();
        let mut buf = [0u8; 8 * 64];
        loop {
            match self.file.read(&mut buf) {
                Ok(n) if n >= 8 => {
                    for chunk in buf[..n].chunks_exact(8) {
                        let value = i16::from_le_bytes([chunk[4], chunk[5]]);
                        let etype = chunk[6] & 0x7f; // ignore INIT
                        let number = chunk[7];
                        let ev = JsEvent {
                            value,
                            etype,
                            number,
                        };
                        if ev.is_axis() {
                            let idx = number as usize;
                            if idx >= self.axes.len() {
                                self.axes.resize(idx + 1, 0);
                            }
                            self.axes[idx] = value;
                        }
                        out.push(ev);
                    }
                    if n < buf.len() {
                        break;
                    }
                }
                _ => break,
            }
        }
        out
    }
    fn axis(&self, i: usize) -> f32 {
        self.axes.get(i).copied().unwrap_or(0) as f32 / 32767.0
    }
}

fn libc_o_nonblock() -> i32 {
    // O_NONBLOCK is 00004000 on Linux.
    0o4000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdl_layout_maps_standard_12_button_gamepad() {
        assert_eq!(button_at(Layout::Sdl, 6), PadButton::L2);
        assert_eq!(button_at(Layout::Sdl, 7), PadButton::R2);
        assert_eq!(button_at(Layout::Sdl, 8), PadButton::Select);
        assert_eq!(button_at(Layout::Sdl, 9), PadButton::Start);
        assert_eq!(button_at(Layout::Sdl, 10), PadButton::L3);
        assert_eq!(button_at(Layout::Sdl, 11), PadButton::R3);
    }

    #[test]
    fn deck_xpad_layout_maps_start_7_l3_9_r3_10() {
        assert_eq!(button_at(Layout::Xpad, 0), PadButton::A);
        assert_eq!(button_at(Layout::Xpad, 4), PadButton::Lb);
        assert_eq!(button_at(Layout::Xpad, 5), PadButton::Rb);
        assert_eq!(button_at(Layout::Xpad, 6), PadButton::Select);
        assert_eq!(button_at(Layout::Xpad, 7), PadButton::Start);
        assert_eq!(button_at(Layout::Xpad, 8), PadButton::Ignore);
        assert_eq!(button_at(Layout::Xpad, 9), PadButton::L3);
        assert_eq!(button_at(Layout::Xpad, 10), PadButton::R3);
        assert_eq!(button_at(Layout::Xpad, 11), PadButton::Ignore);
    }

    #[test]
    fn xpad_buttons_emit_menu_fine_and_theme_events() {
        let mut pad = Pad {
            inner: None,
            last: Instant::now(),
            fine: false,
            acc: [0.0; 2],
            left_sel: 0,
            right_sel: 0,
            prev_l2: false,
            prev_r2: false,
            dead: 0.42,
            speed: 4.0,
            fine_speed: 1.2,
            absolute_mode: false,
            abs_target: [0; 7],
        };
        let press = |n| JsEvent {
            value: 1,
            etype: 0x01,
            number: n,
        };
        let mut out = Vec::new();
        pad.on_linux_event(press(7), Layout::Xpad, &mut out);
        assert!(matches!(out.as_slice(), [PadEvent::Menu]));
        out.clear();
        pad.on_linux_event(press(9), Layout::Xpad, &mut out);
        assert!(pad.fine, "L3 on Deck (btn 9) toggles fine mode");
        out.clear();
        pad.on_linux_event(press(10), Layout::Xpad, &mut out);
        assert!(matches!(out.as_slice(), [PadEvent::NextTheme]));
        out.clear();
        pad.on_linux_event(press(6), Layout::Xpad, &mut out);
        assert!(matches!(out.as_slice(), [PadEvent::Firmware(-1)]));
    }
}
