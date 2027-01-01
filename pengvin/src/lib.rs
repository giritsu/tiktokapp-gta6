//! TikTok phone app for PengVIn, backed by Tinydroid.

mod app;
mod hints;
mod paths;
mod worker;

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use pengvin_mod::actions::{ActionId, KeyChord, PadChord};
use pengvin_mod::config::ConfigId;
use pengvin_mod::input::{PAD_RIGHT_SHOULDER, VK_F8};
use pengvin_mod::overlay::Overlay;
use pengvin_mod::phone::Listing;
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};
use tiktok_core::icon;

pub(crate) enum Event {
    Open {
        volume: f32,
        keep_warm: bool,
        idle_minutes: u32,
        app: u32,
        region: u32,
    },
    Close,
    MoveCursor {
        dx: i16,
        dy: i16,
    },
    MouseDown,
    MouseUp,
    Tap,
    SwipeUp,
    SwipeDown,
    Key(u32),
    Text(String),
    Dismiss,
    Shutdown,
}

pub(crate) struct Shared {
    pub open: AtomicBool,
    pub text_mode: AtomicBool,
    pub swipe_mode: AtomicBool,
    pub mouse_buttons: AtomicU8,
    pub events: Sender<Event>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ConfigIds {
    pub volume: Option<ConfigId>,
    pub keep_warm: Option<ConfigId>,
    pub idle_minutes: Option<ConfigId>,
    pub app: Option<ConfigId>,
    pub region: Option<ConfigId>,
}

pub(crate) struct AppState {
    pub host: Host,
    pub config: OnceLock<ConfigIds>,
    pub shared: Arc<Shared>,
    pub back_last: Mutex<Option<Instant>>,
}

struct TikTokMod {
    app: Arc<AppState>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

unsafe extern "C" fn on_toggle_swipe(user: usize, _id: ActionId) {
    // SAFETY: `user` is the Arc<AppState> kept alive by the phone app registration.
    let app = unsafe { &*(user as *const AppState) };
    app.shared.swipe_mode.fetch_xor(true, Ordering::AcqRel);
}

impl NativeMod for TikTokMod {
    const HAS_MOUSE_LISTENER: bool = true;
    const HAS_OVERLAY: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let (events, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            open: AtomicBool::new(false),
            text_mode: AtomicBool::new(false),
            swipe_mode: AtomicBool::new(false),
            mouse_buttons: AtomicU8::new(0),
            events,
        });
        let app = Arc::new(AppState {
            host,
            config: OnceLock::new(),
            shared: Arc::clone(&shared),
            back_last: Mutex::new(None),
        });
        let pixels = icon::render();
        let listing = Listing {
            key: "tiktok",
            name: "TikTok Lite",
            icon: Some((icon::SIZE, icon::SIZE, &pixels)),
            flags: 0,
            ..Listing::default()
        };
        let id = host
            .phone()
            .add(&listing, Arc::clone(&app))
            .ok_or_else(|| "the phone takes no apps".to_string())?;
        let handle = thread::Builder::new()
            .name("tiktok-worker".to_string())
            .spawn(move || worker::run(host, id, rx, shared))
            .map_err(|error| format!("worker thread: {error}"))?;
        host.log(LogLevel::Info, "TikTok app registered");
        Ok(Self {
            app,
            worker: Mutex::new(Some(handle)),
        })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let user = Arc::as_ptr(&self.app) as usize;
        host.actions()
            .action("toggle_swipe", "TikTok: toggle swipe mode")
            .description("Switch the phone D-pad between the touch cursor and feed swipes.")
            .default_key(KeyChord::key(VK_F8))
            .default_pad(PadChord::new(PAD_RIGHT_SHOULDER))
            .consume(false)
            .on_trigger(on_toggle_swipe, user)
            .ok_or_else(|| "failed to register toggle_swipe".to_string())?;

        let cfg = host.config();
        let ids = ConfigIds {
            volume: cfg.register_float(
                "volume",
                "Audio volume",
                "Playback volume for the phone audio.",
                0.8,
                0.0,
                1.0,
                0.05,
                None,
                0,
            ),
            keep_warm: cfg.register_bool(
                "keep_warm",
                "Keep Tinydroid running",
                "Keep Tinydroid and TikTok alive after closing the tile so reopening is instant. They stop when the game exits or after the idle time.",
                true,
                None,
                0,
            ),
            idle_minutes: cfg.register_int(
                "idle_minutes",
                "Idle shutdown (minutes)",
                "Minutes a closed Tinydroid process stays in memory before it is stopped.",
                3,
                1,
                30,
                1,
                None,
                0,
            ),
            app: cfg.register_choice(
                "app",
                "TikTok app",
                "Which TikTok package Tinydroid opens. Both packages can stay installed; changing this restarts the warm process next time the tile opens.",
                &["TikTok Lite", "TikTok regular"],
                0,
                None,
                0,
            ),
            region: cfg.register_choice(
                "region",
                "Device region",
                "SIM country and locale that Tinydroid reports to apps. Matching your network region helps TikTok risk checks.",
                &[
                    "Indonesia",
                    "United States",
                    "Singapore",
                    "Malaysia",
                    "None",
                ],
                0,
                None,
                0,
            ),
        };
        let _ = self.app.config.set(ids);
        Ok(())
    }

    fn tick(&self, _frame: u32, _dt: f64, _player_ready: bool) {
        self.app.block_game_keys();
        self.app.drain_typed();
    }

    fn on_mouse(&self, buttons: u8, dx: i32, dy: i32, wheel: i32) -> bool {
        self.app.on_mouse(buttons, dx, dy, wheel)
    }

    fn overlay(&self, surface: &Overlay) {
        if self.app.shared.open.load(Ordering::Acquire) {
            let text_mode = self.app.shared.text_mode.load(Ordering::Acquire);
            hints::draw(surface, text_mode);
        }
    }

    fn shutdown(&self) {
        let _ = self.app.shared.events.send(Event::Shutdown);
        let handle = self
            .worker
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

declare_mod!(TikTokMod);

#[cfg(test)]
mod tests {
    #[test]
    fn phone_screen_matches_core_dimensions() {
        assert_eq!(
            pengvin_mod::phone::SCREEN_WIDTH as usize,
            tiktok_core::screen::WIDTH
        );
        assert_eq!(
            pengvin_mod::phone::SCREEN_HEIGHT as usize,
            tiktok_core::screen::HEIGHT
        );
        assert_eq!(
            tiktok_core::tinydroid::SCREEN_WIDTH as usize,
            tiktok_core::screen::WIDTH
        );
        assert_eq!(
            tiktok_core::tinydroid::SCREEN_HEIGHT as usize,
            tiktok_core::screen::HEIGHT
        );
    }
}
