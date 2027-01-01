//! Phone app callbacks: maps PengVIn presses to pointer, swipe and key input.

use std::sync::OnceLock;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use pengvin_mod::LogLevel;
use pengvin_mod::input::{
    MOUSE_LEFT as BUTTON_LEFT, MOUSE_MIDDLE as BUTTON_MIDDLE, MOUSE_RIGHT as BUTTON_RIGHT, VK_BACK,
    VK_DOWN, VK_ESCAPE, VK_F8, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};
use pengvin_mod::phone::{
    self, CLOSED_AWAY, CLOSED_BACK, CLOSED_CALL, CLOSED_MENU, CLOSED_UNDRAWN, PRESS_ACCEPT,
    PRESS_BACK, PRESS_DOWN, PRESS_FIRST, PRESS_LEFT, PRESS_RIGHT, PRESS_SECOND, PRESS_UP,
};
use tiktok_core::cursor::STEP;
use tiktok_core::tinydroid::{
    KEYCODE_BACK, KEYCODE_DEL, KEYCODE_DPAD_LEFT, KEYCODE_DPAD_RIGHT, KEYCODE_ENTER,
};

use crate::{AppState, Event, SOURCE_KEYS, SOURCE_PAD};

const DEFAULT_VOLUME: f64 = 0.8;
const DEFAULT_IDLE_MINUTES: i64 = 3;
const DEFAULT_APP: u32 = 0;
const DEFAULT_REGION: u32 = 0;
const DEFAULT_LOGGING: bool = false;
const DOUBLE_BACK: Duration = Duration::from_millis(600);
const MOUSE_LEFT: u8 = BUTTON_LEFT as u8;
const MOUSE_RIGHT: u8 = BUTTON_RIGHT as u8;
const MOUSE_MIDDLE: u8 = BUTTON_MIDDLE as u8;
const PHONE_KEYS: [u8; 13] = [
    VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_RETURN, VK_BACK, VK_ESCAPE, VK_SPACE, VK_TAB, b'W', b'A',
    b'S', b'D',
];

static BLOCKED_KEYS: OnceLock<Vec<u8>> = OnceLock::new();

fn blocked_keys() -> &'static [u8] {
    BLOCKED_KEYS.get_or_init(|| {
        (0..=u8::MAX)
            .filter(|vk| !PHONE_KEYS.contains(vk))
            .collect()
    })
}

#[derive(Clone, Copy)]
struct Settings {
    volume: f32,
    keep_warm: bool,
    idle_minutes: u32,
    app: u32,
    region: u32,
    logging: bool,
}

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

    fn settings(&self) -> Settings {
        let Some(ids) = self.config.get().copied() else {
            return Settings {
                volume: DEFAULT_VOLUME as f32,
                keep_warm: true,
                idle_minutes: DEFAULT_IDLE_MINUTES as u32,
                app: DEFAULT_APP,
                region: DEFAULT_REGION,
                logging: DEFAULT_LOGGING,
            };
        };
        let host = self.host.config();
        Settings {
            volume: ids
                .volume
                .map_or(DEFAULT_VOLUME, |id| host.get_float(id))
                .clamp(0.0, 1.0) as f32,
            keep_warm: ids.keep_warm.is_none_or(|id| host.get_bool(id)),
            idle_minutes: ids
                .idle_minutes
                .map_or(DEFAULT_IDLE_MINUTES, |id| host.get_int(id))
                .clamp(1, 30) as u32,
            app: ids.app.map_or(DEFAULT_APP, |id| host.get_choice(id)),
            region: ids.region.map_or(DEFAULT_REGION, |id| host.get_choice(id)),
            logging: ids.logging.is_none_or(|id| host.get_bool(id)),
        }
    }

    /// Second press within the window asks the host to close the tile.
    fn double_back(&self, now: Instant) -> bool {
        let mut last = self
            .back_last
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let close = last.is_some_and(|at| now.saturating_duration_since(at) <= DOUBLE_BACK);
        *last = if close { None } else { Some(now) };
        close
    }

    pub(crate) fn note_pad(&self, slot: u32) {
        self.shared.source.store(SOURCE_PAD, Ordering::Release);
        let vendor = self.host.input().pad_vendor(slot);
        self.shared
            .pad_vendor
            .store(vendor as u8, Ordering::Release);
    }

    pub(crate) fn note_keyboard(&self) {
        self.shared.source.store(SOURCE_KEYS, Ordering::Release);
    }

    pub(crate) fn track_keyboard(&self) {
        let input = self.host.input();
        if input.is_key_down(VK_F8) || PHONE_KEYS.iter().any(|&vk| input.is_key_down(vk)) {
            self.note_keyboard();
        }
    }

    /// Mouse events while the tile is open: relative movement drives the touch cursor,
    /// left button drags or taps, right button is Android Back, middle closes the tile.
    pub(crate) fn on_mouse(&self, buttons: u8, dx: i32, dy: i32, wheel: i32) -> bool {
        if dx != 0 || dy != 0 || buttons != 0 || wheel != 0 {
            self.note_keyboard();
        }
        if !self.shared.open.load(Ordering::Acquire) {
            self.shared.mouse_buttons.store(0, Ordering::Release);
            return false;
        }
        let previous = self.shared.mouse_buttons.swap(buttons, Ordering::AcqRel);
        let pressed = |mask: u8| buttons & mask != 0 && previous & mask == 0;
        let released = |mask: u8| buttons & mask == 0 && previous & mask != 0;
        if dx != 0 || dy != 0 {
            self.send(Event::MoveCursor {
                dx: dx.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                dy: dy.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            });
        }
        if pressed(MOUSE_LEFT) {
            self.send(Event::MouseDown);
        }
        if released(MOUSE_LEFT) {
            self.send(Event::MouseUp);
        }
        if pressed(MOUSE_RIGHT) {
            if self.double_back(Instant::now()) {
                self.send(Event::Dismiss);
            } else {
                self.send(Event::Key(KEYCODE_BACK));
            }
        }
        if pressed(MOUSE_MIDDLE) {
            self.send(Event::Dismiss);
        }
        if wheel != 0 {
            self.send(if wheel > 0 {
                Event::SwipeDown
            } else {
                Event::SwipeUp
            });
        }
        true
    }

    /// Keeps game keys from leaking while the phone tile is open. The keys the phone app
    /// itself reads are left through so its D-pad, submit, text mode and back still work.
    pub(crate) fn block_game_keys(&self) {
        if !self.shared.open.load(Ordering::Acquire) {
            return;
        }
        let input = self.host.input_ext();
        for &vk in blocked_keys() {
            input.block_key(vk);
        }
    }

    /// Characters typed on the keyboard while the tile is open.
    pub(crate) fn drain_typed(&self) {
        if !self.shared.open.load(Ordering::Acquire) {
            return;
        }
        let mut typed = String::new();
        self.host.input_ext().drain_typed(&mut typed);
        let text: String = typed
            .chars()
            .filter(|ch| !matches!(ch, '\t' | '\r' | '\u{8}' | '\u{7f}'))
            .collect();
        if text.is_empty() {
            return;
        }
        self.note_keyboard();
        self.shared.text_mode.store(true, Ordering::Release);
        self.send(Event::Text(text));
    }
}

impl phone::App for AppState {
    fn opened(&self) {
        self.shared.open.store(true, Ordering::Release);
        self.shared.mouse_buttons.store(0, Ordering::Release);
        self.shared.text_mode.store(false, Ordering::Release);
        *self
            .back_last
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
        self.host.input_ext().set_want_text(true);
        let settings = self.settings();
        self.shared
            .logging
            .store(settings.logging, Ordering::Release);
        if settings.logging {
            self.host.log(
                LogLevel::Info,
                &format!(
                    "phone app opened (keep warm: {}, idle: {} min, app: {}, region: {})",
                    settings.keep_warm, settings.idle_minutes, settings.app, settings.region
                ),
            );
        }
        self.send(Event::Open {
            volume: settings.volume,
            keep_warm: settings.keep_warm,
            idle_minutes: settings.idle_minutes,
            app: settings.app,
            region: settings.region,
        });
    }

    fn closed(&self, why: u32) {
        self.shared.open.store(false, Ordering::Release);
        self.shared.mouse_buttons.store(0, Ordering::Release);
        self.shared.text_mode.store(false, Ordering::Release);
        *self
            .back_last
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
        self.host.input_ext().set_want_text(false);
        if self.shared.logging.load(Ordering::Acquire) {
            self.host.log(
                LogLevel::Info,
                &format!("phone app closed: {}", close_reason(why)),
            );
        }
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
                } else if self.double_back(Instant::now()) {
                    false
                } else {
                    self.send(Event::Key(KEYCODE_BACK));
                    true
                }
            }
            PRESS_SECOND => {
                if again {
                    return true;
                }
                let on = !text_mode;
                self.shared.text_mode.store(on, Ordering::Release);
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
        if notches == 0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocking_keeps_phone_keys_and_blocks_game_letters() {
        let blocked = blocked_keys();
        assert_eq!(blocked.len(), 256 - PHONE_KEYS.len());
        for vk in PHONE_KEYS {
            assert!(!blocked.contains(&vk), "phone key {vk} must stay visible");
        }
        assert!(blocked.contains(&b'M'));
        assert!(blocked.contains(&b'P'));
    }
}
