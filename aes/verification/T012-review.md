# T012 — Critical review

**Correctness:** `detect_layout()` reads `JSIOCGBUTTONS` (0x80016a12) and `JSIOCGNAME` (0x80806a13) with a sysfs name fallback. Layout selection uses `(nbuttons == 11) || name contains "x-box 360"/"xbox 360"`, so the Deck's inputplumber pad selects `Xpad` while Steam Input's 12-button pad selects `Sdl`. `button_at()` is a pure mapping verified for both layouts; `on_linux_event()` dispatches semantics instead of raw numbers, eliminating the previous collision where Start/Select also cycled the right knob.

**Evidence:** on-device `jstest`/`evtest`/ioctl readings match `button_at(Layout::Xpad, ...)` exactly; 3 new unit tests cover both layouts and emitted events; on-device startup log confirms `Xpad layout` detection.

**Simplicity:** no new dependency (`extern "C" ioctl` only), ~90 lines including tests. No on-disk format or upstream core changes.

**Residual risk:** If Steam Input on the Deck later switches `/dev/input/js0` to a 12-button virtual pad, `JSIOCGBUTTONS` returns 12 and `Sdl` is selected automatically. Physical button press confirmation remains with the operator.

Verdict: **APPROVED WITH CONDITION** — close the R3 visual check after user confirms on hardware.
