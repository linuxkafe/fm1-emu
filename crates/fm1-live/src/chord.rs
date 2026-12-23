//! Chord hold: with a single pointer (no raw multitouch), keys grabbed during one
//! gesture accumulate; lifting the pointer with two or more held latches them, so a
//! chord keeps sounding until the next press or a timeout. A lone key still releases
//! as it always has.
//!
//! Pure: no I/O, time passed in — the whole state machine is unit-tested.

use std::time::Instant;

pub struct Chord {
    /// The keys this gesture is holding, in the order they were grabbed.
    keys: Vec<usize>,
    /// The pointer went up with two or more keys: they keep sounding.
    latched: bool,
    latched_at: Option<Instant>,
    /// `auto` resolved: on only where a coalesced pointer stands in for the fingers.
    enabled: bool,
}

impl Chord {
    pub fn new(enabled: bool) -> Self {
        Chord {
            keys: Vec::new(),
            latched: false,
            latched_at: None,
            enabled,
        }
    }

    /// Set on start: `FM1_CHORD_HOLD` = 1 on, 0 off, unset/auto on when the raw
    /// multitouch node is unavailable (the single pointer is the Deck's touch).
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// A new pointer down on key `k`. Replaces a latched chord (its keys are the
    /// ones released now — the simultaneous press that lets them go) and starts
    /// the gesture.
    pub fn down(&mut self, k: usize) -> Vec<usize> {
        let mut rel = if self.latched {
            self.keys.drain(..).collect()
        } else {
            Vec::new()
        };
        self.latched = false;
        self.latched_at = None;
        if self.enabled {
            // a second finger re-registered on the coalesced pointer: the chord it
            // was part of had latched; those keys go with the new press
            rel.extend(self.keys.drain(..));
            self.keys.push(k);
        } else {
            self.keys.clear();
            self.keys.push(k);
        }
        rel
    }

    /// The pointer glided to key `k` while still down: with hold on, `k` joins the
    /// chord — the previous keys are not released (another key is pressed at the
    /// same time, so none of them may go). Hold off: the pointer's single grab
    /// moves to `k`, as it always has.
    pub fn glide(&mut self, k: usize) {
        if !self.enabled {
            self.keys.clear();
        }
        if !self.keys.contains(&k) {
            self.keys.push(k);
        }
    }

    /// The pointer went up: one key releases now; a chord latches and keeps
    /// sounding (released by the next `down`, or `tick` after `hold`).
    pub fn up(&mut self, now: Instant) -> Vec<usize> {
        if self.enabled && self.keys.len() > 1 {
            self.latched = true;
            self.latched_at = Some(now);
            return Vec::new();
        }
        let rel = self.keys.drain(..).collect();
        self.latched = false;
        self.latched_at = None;
        rel
    }

    /// Each frame: a latched chord that has sat untouched past `hold` releases
    /// (`hold` zero: it waits for the next press instead).
    pub fn tick(&mut self, now: Instant, hold: std::time::Duration) -> Vec<usize> {
        if !self.latched {
            return Vec::new();
        }
        if hold.is_zero() {
            // No timeout; wait for the next press
            return Vec::new();
        }
        if now.duration_since(self.latched_at.unwrap_or(now)) >= hold {
            let rel = self.keys.drain(..).collect();
            self.latched = false;
            self.latched_at = None;
            rel
        } else {
            Vec::new()
        }
    }

    /// What the UI holds down now (keys of the gesture, latched or live).
    pub fn held(&self) -> &[usize] {
        &self.keys
    }

    /// Forget everything (a menu opened, the window lost focus) — the keys release.
    pub fn release_all(&mut self) -> Vec<usize> {
        let rel = self.keys.drain(..).collect();
        self.latched = false;
        self.latched_at = None;
        rel
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && !self.latched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Instant {
        // a clock the tests can walk: `Instant`'s offset from a base, clamped sane
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let base = BASE.get_or_init(Instant::now);
        *base + std::time::Duration::from_millis(ms)
    }

    #[test]
    fn a_lone_key_still_releases_when_the_pointer_lifts() {
        let mut c = Chord::new(true);
        let rel = c.down(5);
        assert!(rel.is_empty());
        let rel = c.up(at(0));
        assert_eq!(rel, [5], "a single key goes on up");
        assert!(c.is_empty());
    }

    #[test]
    fn gliding_builds_a_chord_and_lifting_latches_it() {
        let mut c = Chord::new(true);
        c.down(3);
        c.glide(7);
        assert_eq!(
            c.held(),
            [3, 7],
            "both keys sound while the pointer is down"
        );
        let rel = c.up(at(400));
        assert!(rel.is_empty(), "the chord must not collapse on lift");
        assert!(c.keys.is_empty() == false, "it is latched, still held");
        // a second press lets the old chord go
        let rel = c.down(9);
        assert_eq!(rel, [3, 7], "the new press releases the latched chord");
        assert_eq!(c.held(), [9]);
    }

    #[test]
    fn a_latched_chord_releases_when_left_past_the_hold() {
        let mut c = Chord::new(true);
        c.down(1);
        c.glide(2);
        c.up(at(0));
        assert!(
            c.tick(at(300), std::time::Duration::from_millis(500))
                .is_empty(),
            "still inside the hold"
        );
        let rel = c.tick(at(600), std::time::Duration::from_millis(500));
        assert_eq!(rel, [1, 2], "past the hold, the chord goes");
        assert!(c.is_empty());
    }

    #[test]
    fn a_zero_hold_keeps_the_chord_until_the_next_press() {
        let mut c = Chord::new(true);
        c.down(4);
        c.glide(5);
        c.up(at(0));
        for ms in [1_000u64, 60_000, 3_600_000] {
            assert!(
                c.tick(at(ms), std::time::Duration::ZERO).is_empty(),
                "no timeout ever"
            );
        }
        let rel = c.down(6);
        assert_eq!(rel, [4, 5], "the next press releases it");
    }

    #[test]
    fn disabled_is_the_plain_grab_of_today() {
        let mut c = Chord::new(false);
        c.down(0);
        c.glide(1); // gliding with hold off: the new key takes the pointer's place
        assert_eq!(c.held(), [1], "no accumulation: one key at a time");
        let rel = c.up(at(0));
        assert_eq!(rel, [1], "a lone key releases on lift");
    }

    #[test]
    fn opening_a_menu_lets_go_of_everything_held() {
        let mut c = Chord::new(true);
        c.down(2);
        c.glide(3);
        let rel = c.release_all();
        assert_eq!(rel, [2, 3]);
        assert!(c.is_empty());
    }
}
