//! XInput2 multi-touch reader for minifb's X11 backend.
//!
//! Uses its own x11rb connection to select XI_TouchBegin/Update/End on the
//! minifb window. X11 touch events go only to the selecting client, so this
//! never steals input from minifb's Xlib event loop. No `/dev/input` access or
//! privileges are required — this works for Xorg and Xwayland alike.

use crate::TouchEvent;
use x11rb::{connection::Connection, protocol::xinput, rust_connection::RustConnection};

pub struct XiTouch {
    conn: RustConnection,
}

impl XiTouch {
    pub fn new(window: u32) -> Option<Self> {
        let (conn, _) = x11rb::connect(None).ok()?;
        let ver = xinput::xi_query_version(&conn, 2, 2)
            .ok()?
            .reply()
            .ok()?;
        if ver.major_version < 2 || (ver.major_version == 2 && ver.minor_version < 2) {
            return None;
        }
        let mask = xinput::XIEventMask::TOUCH_BEGIN
            | xinput::XIEventMask::TOUCH_UPDATE
            | xinput::XIEventMask::TOUCH_END;
        // 0 = XIAllDevices: covers slave touch devices as well as masters
        xinput::xi_select_events(
            &conn,
            window,
            &[xinput::EventMask {
                deviceid: 0,
                mask: vec![mask],
            }],
        )
            .ok()?
            .check()
            .ok()?;
        conn.flush().ok()?;
        Some(Self { conn })
    }

    pub fn poll(&mut self) -> Vec<TouchEvent> {
        let mut out = Vec::new();
        while let Ok(Some(ev)) = self.conn.poll_for_event() {
            use x11rb::protocol::Event;
            match ev {
                Event::XinputTouchBegin(e) => out.push(TouchEvent::Down {
                    id: e.detail as i32,
                    x: e.event_x as f32 / 65536.0,
                    y: e.event_y as f32 / 65536.0,
                }),
                Event::XinputTouchUpdate(e) => out.push(TouchEvent::Motion {
                    id: e.detail as i32,
                    x: e.event_x as f32 / 65536.0,
                    y: e.event_y as f32 / 65536.0,
                }),
                Event::XinputTouchEnd(e) => out.push(TouchEvent::Up {
                    id: e.detail as i32,
                }),
                _ => {}
            }
        }
        out
    }
}
