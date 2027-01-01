//! Phone app callbacks: maps PengVIn presses to pointer, swipe and key input.

use std::sync::atomic::Ordering;

use pengvin_mod::LogLevel;
use pengvin_mod::phone::{
    self, CLOSED_AWAY, CLOSED_BACK, CLOSED_CALL, CLOSED_MENU, CLOSED_UNDRAWN, PRESS_ACCEPT,
    PRESS_BACK, PRESS_DOWN, PRESS_FIRST, PRESS_LEFT, PRESS_RIGHT, PRESS_SECOND, PRESS_UP,
};
use tiktok_core::cursor::STEP;
use tiktok_core::tinydroid::{
    KEYCODE_BACK, KEYCODE_DEL, KEYCODE_DPAD_LEFT, KEYCODE_DPAD_RIGHT, KEYCODE_ENTER,
};

use crate::{AppState, Event};

const DEFAULT_VOLUME: f64 = 0.8;
const DEFAULT_IDLE_MINUTES: i64 = 3;

fn close_reason(why: u32) -> &'static str {
    match why {
        CLOSED_BACK => "back",
        CLOSED_AWAY => "phone away",
        CLOSED_UNDRAWN => "not drawn",
        CLOSED_MENU => "menu",
        CLOSED_CALL => "call",
        _ => "other",
    }
}

impl AppState {
    fn send(&self, event: Event) {
        let _ = self.shared.events.send(event);
    }

    fn settings(&self) -> (f32, bool, u32) {
        let Some(ids) = self.config.get().copied() else {
            return (DEFAULT_VOLUME as f32, true, DEFAULT_IDLE_MINUTES as u32);
        };
        let host = self.host.config();
        let volume = ids
            .volume
            .map_or(DEFAULT_VOLUME, |id| host.get_float(id))
            .clamp(0.0, 1.0) as f32;
        let keep_warm = ids.keep_warm.is_none_or(|id| host.get_bool(id));
        let idle_minutes = ids
            .idle_minutes
            .map_or(DEFAULT_IDLE_MINUTES, |id| host.get_int(id))
            .clamp(1, 30) as u32;
        (volume, keep_warm, idle_minutes)
    }

    /// Characters typed on the keyboard while text mode is on.
    pub(crate) fn drain_typed(&self) {
        if !self.shared.text_mode.load(Ordering::Acquire) {
            return;
        }
        let mut typed = String::new();
        self.host.input_ext().drain_typed(&mut typed);
        let text: String = typed
            .chars()
            .filter(|ch| !matches!(ch, '\t' | '\r' | '\u{8}' | '\u{7f}'))
            .collect();
        if !text.is_empty() {
            self.send(Event::Text(text));
        }
    }
}

impl phone::App for AppState {
    fn opened(&self) {
        self.shared.text_mode.store(false, Ordering::Release);
        self.host.input_ext().set_want_text(false);
        let (volume, keep_warm, idle_minutes) = self.settings();
        self.host.log(
            LogLevel::Info,
            &format!("phone app opened (keep warm: {keep_warm}, idle: {idle_minutes} min)"),
        );
        self.send(Event::Open {
            volume,
            keep_warm,
            idle_minutes,
        });
    }

    fn closed(&self, why: u32) {
        self.shared.text_mode.store(false, Ordering::Release);
        self.host.input_ext().set_want_text(false);
        self.host.log(
            LogLevel::Info,
            &format!("phone app closed: {}", close_reason(why)),
        );
        self.send(Event::Close);
    }

    fn press(&self, press: u32, again: bool) -> bool {
        let text_mode = self.shared.text_mode.load(Ordering::Acquire);
        let swipe_mode = self.shared.swipe_mode.load(Ordering::Acquire);
        match press {
            PRESS_BACK => {
                if text_mode {
                    self.send(Event::Key(KEYCODE_DEL));
                    true
                } else {
                    false
                }
            }
            PRESS_SECOND => {
                if again {
                    return true;
                }
                let on = !text_mode;
                self.shared.text_mode.store(on, Ordering::Release);
                self.host.input_ext().set_want_text(on);
                true
            }
            PRESS_ACCEPT => {
                if again {
                    return true;
                }
                if text_mode {
                    self.send(Event::Key(KEYCODE_ENTER));
                } else {
                    self.send(Event::Tap);
                }
                true
            }
            PRESS_FIRST => {
                if again || text_mode {
                    return true;
                }
                self.send(Event::Key(KEYCODE_BACK));
                true
            }
            PRESS_UP => {
                if !text_mode {
                    if swipe_mode {
                        if !again {
                            self.send(Event::SwipeDown);
                        }
                    } else {
                        self.send(Event::MoveCursor { dx: 0, dy: -STEP });
                    }
                }
                true
            }
            PRESS_DOWN => {
                if !text_mode {
                    if swipe_mode {
                        if !again {
                            self.send(Event::SwipeUp);
                        }
                    } else {
                        self.send(Event::MoveCursor { dx: 0, dy: STEP });
                    }
                }
                true
            }
            PRESS_LEFT => {
                if text_mode {
                    self.send(Event::Key(KEYCODE_DPAD_LEFT));
                } else if !swipe_mode {
                    self.send(Event::MoveCursor { dx: -STEP, dy: 0 });
                }
                true
            }
            PRESS_RIGHT => {
                if text_mode {
                    self.send(Event::Key(KEYCODE_DPAD_RIGHT));
                } else if !swipe_mode {
                    self.send(Event::MoveCursor { dx: STEP, dy: 0 });
                }
                true
            }
            _ => false,
        }
    }

    fn wheel(&self, notches: i32) {
        if notches == 0 || self.shared.text_mode.load(Ordering::Acquire) {
            return;
        }
        let event = if notches > 0 {
            Event::SwipeDown
        } else {
            Event::SwipeUp
        };
        self.send(event);
    }
}
