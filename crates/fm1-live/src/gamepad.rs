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
        eprintln!("pad-probe: press buttons for {secs}s (R3, L3, Start, Back)…");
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
        let (events, axes, rate) = {
            let Some(js) = self.inner.as_mut() else {
                return;
            };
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
            (events, [lx, rx, l2a, r2a], speed * dt)
        };
        for e in events {
            self.on_linux_event(e, out);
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

    fn on_linux_event(&mut self, e: JsEvent, out: &mut Vec<PadEvent>) {
        let key = |id: u8, down: bool| PadEvent::Action(Action::Key { id, down });
        if e.is_button() {
            let down = e.value != 0;
            match e.number {
                0 => out.push(key(12, down)), // A -> PLAY
                1 => out.push(key(13, down)), // B -> REC
                2 => out.push(key(9, down)),  // X -> SAVE
                3 => out.push(key(8, down)),  // Y -> HOME
                4 => {
                    if down {
                        self.cycle_left(-1, out);
                    }
                } // LB -> prev left knob
                5 => {
                    if down {
                        self.cycle_left(1, out);
                    }
                } // RB -> next left knob
                6 => {
                    if down {
                        self.cycle_right(-1, out);
                    }
                } // L2 button fallback
                7 => {
                    if down {
                        self.cycle_right(1, out);
                    }
                } // R2 button fallback
                8 => {
                    if down {
                        out.push(PadEvent::Firmware(-1));
                    }
                } // Select/Back -> prev firmware
                9 => {
                    if down {
                        out.push(PadEvent::Menu);
                    }
                } // Start -> toggle firmware menu
                10 => {
                    if down {
                        self.fine = !self.fine;
                        let mode = if self.fine { "FINE" } else { "NORMAL" };
                        out.push(PadEvent::Note(format!("speed: {mode}")));
                    }
                } // L3 -> toggle fine/normal speed
                11 => {
                    if down {
                        out.push(PadEvent::NextTheme);
                    }
                } // R3 -> cycle panel theme
                _ => {}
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

#[derive(Clone, Copy, Debug)]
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

struct LinuxJs {
    file: std::fs::File,
    axes: Vec<i16>,
}
impl LinuxJs {
    fn open_any() -> Option<Self> {
        for path in ["/dev/input/js0", "/dev/input/js1"] {
            let f = std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc_o_nonblock())
                .open(path);
            if let Ok(file) = f {
                eprintln!("gamepad: opened {path}");
                return Some(Self {
                    file,
                    axes: vec![0; 16],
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
