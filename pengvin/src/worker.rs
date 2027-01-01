//! Worker thread: keeps Tinydroid warm, connects its screen socket and paints the phone.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use pengvin_mod::{Host, LogLevel};
use tiktok_core::cursor::Cursor;
use tiktok_core::gesture::{Gesture, Runner as Gestures};
use tiktok_core::screen;
use tiktok_core::tinydroid::{self, Framebuffer, TouchPhase};
use tiktok_core::ws::{self, Decoder, Event as WsEvent};

use crate::{Event, Shared, paths};

const READ_TIMEOUT: Duration = Duration::from_millis(3);
const WRITE_TIMEOUT: Duration = Duration::from_millis(500);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_millis(500);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const RESUMED_CONNECT_TIMEOUT: Duration = Duration::from_millis(600);
const ACTIVE_WAIT: Duration = Duration::from_millis(3);
const IDLE_WAIT: Duration = Duration::from_millis(50);
const PROCESS_CHECK_INTERVAL: Duration = Duration::from_millis(500);
const LOG_FILE: &str = "tinydroid.log";
const SOCKET_FILE: &str = "tinydroid.sock";
const MASK: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];
const TEXT_MODE_BANNER: &str = "Text mode: Tab or pad Y to leave";
const SWIPE_MODE_BANNER: &str = "Swipe mode: Up/Down scrolls";

pub fn run(host: Host, app_id: u32, rx: Receiver<Event>, shared: Arc<Shared>) {
    let mut worker = Worker::new(host, app_id, shared);
    worker.main(rx);
}

struct Worker {
    host: Host,
    app_id: u32,
    shared: Arc<Shared>,
    icon: Vec<u8>,
    fb: Framebuffer,
    present: Vec<u8>,
    status_buf: Vec<u8>,
    process: Option<Process>,
    conn: Option<Connection>,
    screen_ready: bool,
    status_visible: bool,
    needs_paint: bool,
    last_text_mode: bool,
    last_swipe_mode: bool,
    cursor: Cursor,
    dragging: bool,
    keep_warm: bool,
    idle_minutes: u32,
    volume: f32,
    app: u32,
    region: u32,
    logging: bool,
    restart: bool,
    idle_since: Option<Instant>,
    last_process_check: Instant,
}

struct Process {
    pid: i32,
    socket: PathBuf,
    apk: PathBuf,
    region: u32,
    logging: bool,
}

struct Connection {
    stream: UnixStream,
    decoder: Decoder,
    gestures: Gestures,
    audio: Option<u32>,
    pcm: Vec<f32>,
    out: Vec<u8>,
}

impl Worker {
    fn new(host: Host, app_id: u32, shared: Arc<Shared>) -> Self {
        Self {
            host,
            app_id,
            shared,
            icon: tiktok_core::icon::render(),
            fb: Framebuffer::new(screen::WIDTH as u32, screen::HEIGHT as u32),
            present: vec![0; screen::BUFFER_LEN],
            status_buf: vec![0; screen::BUFFER_LEN],
            process: None,
            conn: None,
            screen_ready: false,
            status_visible: false,
            needs_paint: false,
            last_text_mode: false,
            last_swipe_mode: false,
            cursor: Cursor::new(),
            dragging: false,
            keep_warm: true,
            idle_minutes: 3,
            volume: 0.8,
            app: paths::APP_LITE,
            region: 0,
            logging: false,
            restart: false,
            idle_since: None,
            last_process_check: Instant::now(),
        }
    }

    fn log(&self, level: LogLevel, message: &str) {
        if self.logging {
            self.host.log(level, message);
        }
    }

    fn main(&mut self, rx: Receiver<Event>) {
        loop {
            let mut stop = false;
            loop {
                match rx.try_recv() {
                    Ok(Event::Open {
                        volume,
                        keep_warm,
                        idle_minutes,
                        app,
                        region,
                    }) => {
                        if self.open(volume, keep_warm, idle_minutes, app, region, &rx) {
                            stop = true;
                            break;
                        }
                    }
                    Ok(event) => {
                        if self.handle(event) {
                            stop = true;
                            break;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        stop = true;
                        break;
                    }
                }
            }
            if stop {
                break;
            }

            self.tick();
            if self.restart {
                self.restart = false;
                self.log(
                    LogLevel::Info,
                    "Tinydroid was on its home screen; restarting TikTok",
                );
                let (volume, keep_warm, idle_minutes, app, region) = (
                    self.volume,
                    self.keep_warm,
                    self.idle_minutes,
                    self.app,
                    self.region,
                );
                self.disconnect();
                self.stop_process();
                self.clear_frame();
                if self.shared.open.load(std::sync::atomic::Ordering::Acquire) {
                    if self.open(volume, keep_warm, idle_minutes, app, region, &rx) {
                        break;
                    }
                    continue;
                }
            }
            self.check_modes();
            self.paint_if_needed();

            let wait = if self.conn.is_some() {
                ACTIVE_WAIT
            } else {
                IDLE_WAIT
            };
            match rx.recv_timeout(wait) {
                Ok(Event::Open {
                    volume,
                    keep_warm,
                    idle_minutes,
                    app,
                    region,
                }) => {
                    if self.open(volume, keep_warm, idle_minutes, app, region, &rx) {
                        break;
                    }
                }
                Ok(event) => {
                    if self.handle(event) {
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.shutdown();
    }

    fn handle(&mut self, event: Event) -> bool {
        match event {
            Event::Open { .. } => false,
            Event::Close => {
                self.disconnect();
                let alive = self
                    .process
                    .as_ref()
                    .is_some_and(|process| process_alive(process.pid));
                if self.keep_warm && alive {
                    self.idle_since = Some(Instant::now());
                    self.status_visible = false;
                    self.needs_paint = false;
                } else {
                    self.stop_process();
                    self.clear_frame();
                }
                false
            }
            Event::MoveCursor { dx, dy } => {
                self.cursor.move_by(dx, dy);
                if self.conn.is_some() && self.screen_ready && !self.status_visible {
                    if self.dragging {
                        let (x, y) = self.cursor.position();
                        if let Some(conn) = self.conn.as_mut() {
                            conn.send(&tinydroid::touch(
                                TouchPhase::Move,
                                u32::from(x),
                                u32::from(y),
                            ));
                        }
                    }
                    self.needs_paint = true;
                }
                false
            }
            Event::MouseDown => {
                self.mouse_down();
                false
            }
            Event::MouseUp => {
                self.mouse_up();
                false
            }
            Event::Tap => {
                let (x, y) = self.cursor.position();
                self.request_gesture(Gesture::Tap { x, y });
                false
            }
            Event::SwipeUp => {
                self.request_gesture(Gesture::SwipeUp);
                false
            }
            Event::SwipeDown => {
                self.request_gesture(Gesture::SwipeDown);
                false
            }
            Event::Key(keycode) => {
                if let Some(conn) = self.conn.as_mut() {
                    send_key(conn, keycode);
                }
                false
            }
            Event::Text(text) => {
                if let Some(conn) = self.conn.as_mut() {
                    let command = tinydroid::text(&text);
                    send_text(&mut conn.stream, &mut conn.out, &command);
                }
                false
            }
            Event::Dismiss => {
                let _ = self.host.phone().close(self.app_id);
                false
            }
            Event::Shutdown => true,
        }
    }

    fn request_gesture(&mut self, gesture: Gesture) {
        if self.dragging {
            return;
        }
        if self.screen_ready
            && !self.status_visible
            && let Some(conn) = self.conn.as_mut()
        {
            conn.gestures.request(gesture);
        }
    }

    fn mouse_down(&mut self) {
        if self.dragging || !self.screen_ready || self.status_visible {
            return;
        }
        let (x, y) = self.cursor.position();
        let Some(conn) = self.conn.as_mut() else {
            return;
        };
        if conn.gestures.active() {
            conn.send(&tinydroid::touch(
                TouchPhase::Cancel,
                u32::from(x),
                u32::from(y),
            ));
        }
        conn.gestures = Gestures::new();
        conn.send(&tinydroid::touch(
            TouchPhase::Down,
            u32::from(x),
            u32::from(y),
        ));
        self.dragging = true;
    }

    fn mouse_up(&mut self) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        let (x, y) = self.cursor.position();
        if let Some(conn) = self.conn.as_mut() {
            conn.send(&tinydroid::touch(
                TouchPhase::Up,
                u32::from(x),
                u32::from(y),
            ));
        }
    }

    /// Starts Tinydroid or reconnects to the warm process. Returns true when shutdown was requested.
    fn open(
        &mut self,
        volume: f32,
        keep_warm: bool,
        idle_minutes: u32,
        app: u32,
        region: u32,
        rx: &Receiver<Event>,
    ) -> bool {
        let logging = self
            .shared
            .logging
            .load(std::sync::atomic::Ordering::Acquire);
        self.keep_warm = keep_warm;
        self.idle_minutes = idle_minutes.clamp(1, 30);
        self.volume = volume;
        self.app = app;
        self.region = region;
        self.logging = logging;
        self.idle_since = None;
        self.last_text_mode = self
            .shared
            .text_mode
            .load(std::sync::atomic::Ordering::Acquire);
        self.last_swipe_mode = self
            .shared
            .swipe_mode
            .load(std::sync::atomic::Ordering::Acquire);
        self.disconnect();

        let data_dir = PathBuf::from(self.host.data_dir());
        let mod_dir = PathBuf::from(self.host.mod_dir());
        let Some(apk) = paths::find_apk(&data_dir, &mod_dir, app) else {
            self.log(LogLevel::Warn, "TikTok APK not found");
            let detail = [
                format!("Put {} in the mod data folder:", paths::apk_names(app)),
                data_dir.display().to_string(),
                "Or set TIKTOK_APK.".to_string(),
            ];
            self.show_status("TikTok APK not found", &detail);
            return false;
        };
        let apk = fs::canonicalize(&apk).unwrap_or(apk);

        if let Some(process) = self.process.as_ref() {
            let same = process.apk == apk && process.region == region && process.logging == logging;
            let pid = process.pid;
            let socket = process.socket.clone();
            if same
                && process_alive(pid)
                && let Ok((stream, pending)) = connect(&socket, RESUMED_CONNECT_TIMEOUT)
            {
                let mut conn = Connection::new(stream, pending);
                open_audio(self.host, &mut conn, volume, logging);
                send_key(&mut conn, tinydroid::KEYCODE_MEDIA_PLAY);
                self.conn = Some(conn);
                if self.screen_ready {
                    self.status_visible = false;
                    self.needs_paint = true;
                } else {
                    self.status_visible = true;
                    self.needs_paint = false;
                    self.host.phone().paint(self.app_id, &self.status_buf);
                }
                self.log(LogLevel::Info, &format!("Tinydroid resumed (pid {pid})"));
                return false;
            }
            self.stop_process();
            self.clear_frame();
        }

        self.cursor.reset();
        self.dragging = false;
        let Some(binary) = paths::find_tinydroid(&data_dir, &mod_dir) else {
            self.log(LogLevel::Warn, "Tinydroid not found");
            let detail = [
                "Extract a Tinydroid release into the mod folder under tinydroid/, add tinydroid to PATH, or set TINYDROID_BIN.".to_string(),
            ];
            self.show_status("Tinydroid not found", &detail);
            return false;
        };
        let binary = fs::canonicalize(&binary).unwrap_or(binary);

        let tinydroid_data = data_dir.join("tinydroid");
        if let Err(error) = fs::create_dir_all(&tinydroid_data) {
            self.log(LogLevel::Error, &format!("create data dir: {error}"));
            let detail = [
                format!("Could not create {}:", tinydroid_data.display()),
                error.to_string(),
            ];
            self.show_status("Data folder unavailable", &detail);
            return false;
        }
        let socket_path = data_dir.join(SOCKET_FILE);
        let _ = fs::remove_file(&socket_path);
        let log_path = data_dir.join(LOG_FILE);
        let log_hint = log_hint(&data_dir, logging);
        let log = if logging {
            match open_log(&log_path) {
                Ok(file) => Some(file),
                Err(error) => {
                    let detail = [format!("Could not open {}: {error}", log_path.display())];
                    self.show_status("Log file unavailable", &detail);
                    return false;
                }
            }
        } else {
            None
        };
        let log_err = match log.as_ref().map(File::try_clone) {
            Some(Ok(file)) => Some(file),
            Some(Err(error)) => {
                let detail = [format!("Could not open {}: {error}", log_path.display())];
                self.show_status("Log file unavailable", &detail);
                return false;
            }
            None => None,
        };
        let (binary_text, socket_text, data_text, apk_text) = match (
            path_text(&binary),
            path_text(&socket_path),
            path_text(&tinydroid_data),
            path_text(&apk),
        ) {
            (Ok(binary), Ok(socket), Ok(data), Ok(apk)) => (binary, socket, data, apk),
            _ => {
                let detail = ["A path for Tinydroid is not valid UTF-8.".to_string()];
                self.show_status("Tinydroid path unavailable", &detail);
                return false;
            }
        };

        let browser_text = match paths::find_browser(&data_dir, &mod_dir)
            .as_deref()
            .map(path_text)
        {
            Some(Ok(text)) => Some(text.to_string()),
            Some(Err(_)) => {
                let detail = ["The bundled browser path is not valid UTF-8.".to_string()];
                self.show_status("Browser path unavailable", &detail);
                return false;
            }
            None => None,
        };
        if let Some(browser) = &browser_text {
            self.log(LogLevel::Info, &format!("web engine: {browser}"));
        }

        self.show_logo();
        let installed = installed_guest_path(&tinydroid_data, app);
        let mut args: Vec<String> = Vec::new();
        if let Some(browser) = &browser_text {
            args.push("/usr/bin/env".to_string());
            args.push(format!("TINYDROID_BROWSER={browser}"));
        }
        let (sim, locale) = region_args(region);
        args.extend([
            binary_text.to_string(),
            "--serve-unix".to_string(),
            socket_text.to_string(),
            "--net".to_string(),
            "--no-stats".to_string(),
            "--log".to_string(),
            if logging { "4" } else { "8" }.to_string(),
        ]);
        if let Some(sim) = sim {
            args.push("--sim".to_string());
            args.push(sim.to_string());
        }
        args.extend([
            "--locale".to_string(),
            locale.to_string(),
            "--size".to_string(),
            format!("{}x{}", tinydroid::SCREEN_WIDTH, tinydroid::SCREEN_HEIGHT),
            "--dpi".to_string(),
            tinydroid::SCREEN_DPI.to_string(),
            "--data".to_string(),
            data_text.to_string(),
        ]);
        if let Some(guest) = &installed {
            args.push("--open".to_string());
            args.push(guest.clone());
        } else {
            args.push(apk_text.to_string());
        }
        let argv: Vec<&str> = args.iter().map(String::as_str).collect();
        let started = match self.host.programs().start(&argv, None, 0, true) {
            Ok(started) => started,
            Err(error) => {
                self.log(LogLevel::Error, &format!("start Tinydroid: {error}"));
                let hint = match error.raw_os_error() {
                    Some(code) if code == libc::EACCES || code == libc::ENETUNREACH => {
                        "Restart PengVIn with TikTok enabled so its network helper starts."
                    }
                    _ => "Check the Tinydroid binary and the log.",
                };
                let detail = [error.to_string(), hint.to_string(), log_hint.clone()];
                self.show_status("Tinydroid did not start", &detail);
                return false;
            }
        };
        let pid = started.pid as i32;
        spawn_log_reader(started.output, log);
        spawn_log_reader(started.errors, log_err);
        self.log(
            LogLevel::Info,
            &format!(
                "started {} (pid {pid}, app: {}, region: {region}, locale: {locale}, {})",
                binary.display(),
                if app == paths::APP_REGULAR {
                    "TikTok"
                } else {
                    "TikTok Lite"
                },
                if installed.is_some() {
                    "installed app"
                } else {
                    "install archive"
                }
            ),
        );

        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let (stream, pending) = loop {
            if let Ok(event) = rx.try_recv() {
                match event {
                    Event::Close => {
                        stop_process_pid(pid);
                        let _ = fs::remove_file(&socket_path);
                        self.log(LogLevel::Info, "start cancelled");
                        return false;
                    }
                    Event::Shutdown => {
                        stop_process_pid(pid);
                        let _ = fs::remove_file(&socket_path);
                        return true;
                    }
                    _ => {}
                }
            }
            if !process_alive(pid) {
                let exit = "Tinydroid exited before the screen was ready.".to_string();
                self.log(LogLevel::Error, &exit);
                let _ = fs::remove_file(&socket_path);
                let detail = [exit, log_hint.clone()];
                self.show_status("Tinydroid stopped", &detail);
                return false;
            }
            if let Ok(stream) = UnixStream::connect(&socket_path) {
                match handshake(stream) {
                    Ok((stream, pending)) => break (stream, pending),
                    Err(error) => {
                        stop_process_pid(pid);
                        let _ = fs::remove_file(&socket_path);
                        self.log(LogLevel::Error, &format!("screen handshake: {error}"));
                        let detail = [error, log_hint.clone()];
                        self.show_status("Tinydroid screen handshake failed", &detail);
                        return false;
                    }
                }
            }
            if Instant::now() >= deadline {
                stop_process_pid(pid);
                let _ = fs::remove_file(&socket_path);
                self.log(LogLevel::Error, "timed out waiting for the screen socket");
                let detail = [
                    "The screen socket did not open in time.".to_string(),
                    log_hint.clone(),
                ];
                self.show_status("Tinydroid is not responding", &detail);
                return false;
            }
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(Event::Close) => {
                    stop_process_pid(pid);
                    let _ = fs::remove_file(&socket_path);
                    self.log(LogLevel::Info, "start cancelled");
                    return false;
                }
                Ok(Event::Shutdown) => {
                    stop_process_pid(pid);
                    let _ = fs::remove_file(&socket_path);
                    return true;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    stop_process_pid(pid);
                    let _ = fs::remove_file(&socket_path);
                    return true;
                }
            }
        };

        let mut conn = Connection::new(stream, pending);
        open_audio(self.host, &mut conn, volume, logging);
        self.process = Some(Process {
            pid,
            socket: socket_path,
            apk,
            region,
            logging,
        });
        self.conn = Some(conn);
        self.screen_ready = false;
        self.status_visible = true;
        self.needs_paint = false;
        self.log(LogLevel::Info, &format!("screen connected (pid {pid})"));
        false
    }

    fn tick(&mut self) {
        let now = Instant::now();
        // Reading /proc every poll loop is wasteful. The socket reports a dead process
        // at once; this slower check catches a stopped idle process.
        if now.saturating_duration_since(self.last_process_check) >= PROCESS_CHECK_INTERVAL {
            self.last_process_check = now;
            if self
                .process
                .as_ref()
                .is_some_and(|process| !process_alive(process.pid))
            {
                let active = self.conn.is_some();
                let exit = "Tinydroid stopped.".to_string();
                self.disconnect();
                self.stop_process();
                if active {
                    self.log(LogLevel::Warn, &exit);
                    let detail = [exit, self.log_line()];
                    self.show_status("Tinydroid stopped", &detail);
                } else {
                    self.clear_frame();
                }
                return;
            }
        }

        if self.conn.is_some() {
            let poll = {
                let conn = self.conn.as_mut().expect("checked above");
                conn.poll(self.host, &mut self.fb, now)
            };
            if poll.app_close {
                self.log(LogLevel::Info, "Back at app root; closing tile");
                let _ = self.host.phone().close(self.app_id);
            }
            if poll.home {
                self.restart = true;
            }
            if let Some(end) = poll.ended {
                self.disconnect();
                self.stop_process();
                let log_line = self.log_line();
                match end {
                    End::Disconnected => {
                        self.log(LogLevel::Warn, "screen connection closed");
                        let detail = ["The screen connection closed.".to_string(), log_line];
                        self.show_status("Tinydroid disconnected", &detail);
                    }
                    End::Protocol(text) => {
                        self.log(LogLevel::Error, &text);
                        let detail = [text, log_line];
                        self.show_status("Unreadable screen update", &detail);
                    }
                }
                return;
            }
            if poll.dirty {
                self.screen_ready = true;
                self.status_visible = false;
                self.needs_paint = true;
            }
            return;
        }

        if self.process.is_some() {
            let expired = self.idle_since.is_some_and(|since| {
                now.saturating_duration_since(since)
                    >= Duration::from_secs(u64::from(self.idle_minutes) * 60)
            });
            if expired {
                self.stop_process();
                self.clear_frame();
                self.log(LogLevel::Info, "Tinydroid stopped after idle timeout");
            }
        }
    }

    fn check_modes(&mut self) {
        let text_mode = self
            .shared
            .text_mode
            .load(std::sync::atomic::Ordering::Acquire);
        let swipe_mode = self
            .shared
            .swipe_mode
            .load(std::sync::atomic::Ordering::Acquire);
        if text_mode != self.last_text_mode || swipe_mode != self.last_swipe_mode {
            self.last_text_mode = text_mode;
            self.last_swipe_mode = swipe_mode;
            if self.conn.is_some() && self.screen_ready && !self.status_visible {
                self.needs_paint = true;
            }
        }
    }

    fn paint_if_needed(&mut self) {
        if !self.needs_paint || self.status_visible || !self.screen_ready {
            return;
        }
        let text_mode = self
            .shared
            .text_mode
            .load(std::sync::atomic::Ordering::Acquire);
        let swipe_mode = self
            .shared
            .swipe_mode
            .load(std::sync::atomic::Ordering::Acquire);
        self.present.copy_from_slice(self.fb.rgba());
        if text_mode {
            screen::draw_banner(&mut self.present, TEXT_MODE_BANNER);
        } else {
            let (x, y) = self.cursor.position();
            screen::draw_cursor(&mut self.present, x, y);
            if swipe_mode {
                screen::draw_banner(&mut self.present, SWIPE_MODE_BANNER);
            }
        }
        self.host.phone().paint(self.app_id, &self.present);
        self.needs_paint = false;
    }

    fn show_logo(&mut self) {
        screen::paint_logo(&mut self.status_buf, &self.icon);
        self.host.phone().paint(self.app_id, &self.status_buf);
        self.status_visible = true;
        self.screen_ready = false;
        self.needs_paint = false;
    }

    fn show_status(&mut self, title: &str, detail: &[String]) {
        screen::paint_status(&mut self.status_buf, &self.icon, title, detail);
        self.host.phone().paint(self.app_id, &self.status_buf);
        self.status_visible = true;
        self.screen_ready = false;
        self.needs_paint = false;
    }

    fn clear_frame(&mut self) {
        self.screen_ready = false;
        self.status_visible = false;
        self.needs_paint = false;
        self.fb.clear();
    }

    fn disconnect(&mut self) {
        if let Some(mut conn) = self.conn.take() {
            if conn.gestures.active() || self.dragging {
                let (x, y) = self.cursor.position();
                let cancel = tinydroid::touch(TouchPhase::Cancel, u32::from(x), u32::from(y));
                send_text(&mut conn.stream, &mut conn.out, &cancel);
            }
            self.dragging = false;
            send_key(&mut conn, tinydroid::KEYCODE_MEDIA_PAUSE);
            if let Some(handle) = conn.audio.take() {
                self.host.audio().stream_close(handle);
            }
            let _ = conn.stream.shutdown(Shutdown::Both);
        }
    }

    fn stop_process(&mut self) {
        if let Some(process) = self.process.take() {
            if process_alive(process.pid) {
                stop_process_pid(process.pid);
                self.log(LogLevel::Info, "Tinydroid stopped");
            }
            let _ = fs::remove_file(&process.socket);
        }
        self.idle_since = None;
    }

    fn shutdown(&mut self) {
        self.disconnect();
        self.stop_process();
        self.clear_frame();
    }

    fn log_line(&self) -> String {
        log_hint(Path::new(self.host.data_dir()), self.logging)
    }
}

impl Connection {
    fn send(&mut self, command: &str) {
        send_text(&mut self.stream, &mut self.out, command);
    }

    fn new(stream: UnixStream, pending: Vec<u8>) -> Self {
        let mut decoder = Decoder::new();
        decoder.feed(&pending);
        Self {
            stream,
            decoder,
            gestures: Gestures::new(),
            audio: None,
            pcm: Vec::new(),
            out: Vec::new(),
        }
    }

    fn poll(&mut self, host: Host, fb: &mut Framebuffer, now: Instant) -> Poll {
        let mut poll = Poll::default();
        let mut buf = [0u8; 8192];
        loop {
            match self.stream.read(&mut buf) {
                Ok(0) => {
                    poll.ended = Some(End::Disconnected);
                    return poll;
                }
                Ok(n) => self.decoder.feed(&buf[..n]),
                Err(error) if is_read_timeout(&error) => break,
                Err(_) => {
                    poll.ended = Some(End::Disconnected);
                    return poll;
                }
            }
        }

        loop {
            match self.decoder.next_event() {
                Ok(Some(WsEvent::Binary)) => {
                    let payload = self.decoder.payload();
                    if tinydroid::is_audio(payload) {
                        if let Some(handle) = self.audio {
                            tinydroid::s16le_to_f32(payload, &mut self.pcm);
                            let audio = host.audio();
                            if audio.stream_queued(handle) < 48_000 {
                                audio.stream_write(handle, &self.pcm);
                            }
                        }
                    } else {
                        if let Err(error) = fb.apply_screen_update(payload) {
                            poll.ended = Some(End::Protocol(error.to_string()));
                            return poll;
                        }
                        poll.dirty = true;
                        // The server counts one picture in flight until the viewer acknowledges it.
                        // Audio chunks are not counted and need no acknowledgement.
                        send_text(&mut self.stream, &mut self.out, "ok");
                    }
                }
                Ok(Some(WsEvent::Text)) => match self.decoder.payload() {
                    b"appclose" => poll.app_close = true,
                    b"home" => poll.home = true,
                    _ => {}
                },
                Ok(Some(WsEvent::Pong)) => {}
                Ok(Some(WsEvent::Ping)) => {
                    let payload = self.decoder.payload().to_vec();
                    self.out.clear();
                    ws::encode_client_frame(ws::OP_PONG, &payload, MASK, &mut self.out);
                    let _ = self.stream.write_all(&self.out);
                }
                Ok(Some(WsEvent::Close)) => {
                    poll.ended = Some(End::Disconnected);
                    return poll;
                }
                Err(error) => {
                    poll.ended = Some(End::Protocol(error.to_string()));
                    return poll;
                }
                Ok(None) => break,
            }
        }

        while let Some(step) = self.gestures.next(now) {
            let command = tinydroid::touch(step.phase, u32::from(step.x), u32::from(step.y));
            send_text(&mut self.stream, &mut self.out, &command);
        }
        poll
    }
}

#[derive(Default)]
struct Poll {
    dirty: bool,
    app_close: bool,
    home: bool,
    ended: Option<End>,
}

enum End {
    Disconnected,
    Protocol(String),
}

fn open_audio(host: Host, conn: &mut Connection, volume: f32, logging: bool) {
    if volume <= 0.001 {
        return;
    }
    match host
        .audio()
        .stream_open(tinydroid::AUDIO_RATE, tinydroid::AUDIO_CHANNELS, volume)
    {
        Some(handle) => {
            conn.audio = Some(handle);
            send_text(&mut conn.stream, &mut conn.out, "sound");
        }
        None => {
            if logging {
                host.log(
                    LogLevel::Warn,
                    "audio stream unavailable; continuing without sound",
                );
            }
        }
    }
}

fn send_text(stream: &mut UnixStream, out: &mut Vec<u8>, text: &str) {
    out.clear();
    ws::encode_client_frame(ws::OP_TEXT, text.as_bytes(), MASK, out);
    let _ = stream.write_all(out);
}

fn send_key(conn: &mut Connection, keycode: u32) {
    let down = tinydroid::key(true, keycode);
    send_text(&mut conn.stream, &mut conn.out, &down);
    let up = tinydroid::key(false, keycode);
    send_text(&mut conn.stream, &mut conn.out, &up);
}

const LITE_PACKAGE: &str = "com.zhiliaoapp.musically.go";
const REGULAR_PACKAGE: &str = "com.zhiliaoapp.musically";

fn installed_guest_path(tinydroid_data: &Path, app: u32) -> Option<String> {
    let package = if app == paths::APP_REGULAR {
        REGULAR_PACKAGE
    } else {
        LITE_PACKAGE
    };
    let data_app = tinydroid_data.join("data/app");
    if data_app.join(package).join("base.apk").is_file() {
        Some(format!("/data/app/{package}"))
    } else if data_app.join(format!("{package}.apk")).is_file() {
        Some(format!("/data/app/{package}.apk"))
    } else {
        None
    }
}

fn region_args(region: u32) -> (Option<&'static str>, &'static str) {
    match region {
        0 => (Some("id"), "id-ID"),
        1 => (Some("us"), "en-US"),
        2 => (Some("sg"), "en-SG"),
        3 => (Some("my"), "en-MY"),
        _ => (None, "en-US"),
    }
}

fn connect(path: &Path, wait: Duration) -> Result<(UnixStream, Vec<u8>), String> {
    let deadline = Instant::now() + wait;
    loop {
        match UnixStream::connect(path) {
            Ok(stream) => return handshake(stream),
            Err(error) => {
                if Instant::now() >= deadline {
                    return Err(error.to_string());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
}

fn path_text(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("Path is not valid UTF-8: {}", path.display()))
}

fn spawn_log_reader(mut pipe: File, mut log: Option<File>) {
    let _ = std::thread::Builder::new()
        .name("tiktok-log".to_string())
        .spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match pipe.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        // Drain output even when logging is off so Tinydroid never
                        // blocks on a full pipe.
                        if let Some(file) = log.as_mut() {
                            let _ = file.write_all(&buf[..n]);
                        }
                    }
                }
            }
        });
}

fn open_log(path: &std::path::Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

fn log_hint(data_dir: &Path, logging: bool) -> String {
    if logging {
        format!("Log: {}", data_dir.join(LOG_FILE).display())
    } else {
        "Turn on Diagnostic logging in settings and retry for details.".to_string()
    }
}

fn handshake(mut stream: UnixStream) -> Result<(UnixStream, Vec<u8>), String> {
    stream
        .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(WRITE_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let host = "127.0.0.1";
    let request = ws::handshake_request(host, ws::CLIENT_KEY);
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("handshake write: {error}"))?;

    let mut response = Vec::new();
    let mut buf = [0u8; 512];
    let deadline = Instant::now() + Duration::from_secs(2);
    let end = loop {
        match stream.read(&mut buf) {
            Ok(0) => return Err("connection closed during handshake".to_string()),
            Ok(n) => {
                response.extend_from_slice(&buf[..n]);
                if let Some(at) = response.windows(4).position(|window| window == b"\r\n\r\n") {
                    break at + 4;
                }
                if response.len() > 4096 {
                    return Err("handshake response too large".to_string());
                }
            }
            Err(error) if is_read_timeout(&error) => {
                if Instant::now() >= deadline {
                    return Err("handshake timed out".to_string());
                }
            }
            Err(error) => return Err(format!("handshake read: {error}")),
        }
    };
    if !ws::handshake_ok(&response[..end]) {
        return Err("server refused the screen connection".to_string());
    }
    let pending = response.split_off(end);
    stream
        .set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|error| error.to_string())?;
    Ok((stream, pending))
}

fn is_read_timeout(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

fn process_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some(close) = stat.rfind(')') else {
        return false;
    };
    let mut fields = stat[close + 1..].split_whitespace();
    matches!(fields.next(), Some(state) if state != "Z")
}

fn parent_pid(pid: i32) -> Option<i32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let close = stat.rfind(')')?;
    let mut fields = stat[close + 1..].split_whitespace();
    let _state = fields.next()?;
    fields.next()?.parse().ok()
}

fn descendants(root: i32, children: &mut HashMap<i32, Vec<i32>>, out: &mut Vec<i32>) {
    out.push(root);
    if let Some(kids) = children.remove(&root) {
        for kid in kids {
            descendants(kid, children, out);
        }
    }
}

fn stop_process_pid(pid: i32) {
    if pid <= 0 || !process_alive(pid) {
        return;
    }
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();
    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(child) = name.parse::<i32>() else {
                continue;
            };
            if let Some(parent) = parent_pid(child) {
                children.entry(parent).or_default().push(child);
            }
        }
    }
    let mut order = Vec::new();
    descendants(pid, &mut children, &mut order);
    for target in order.into_iter().rev() {
        unsafe {
            libc::kill(target, libc::SIGKILL);
        }
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while process_alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;
    use std::process::{Command, Stdio};

    #[test]
    fn installed_apps_use_the_direct_open_path() {
        let root =
            std::env::temp_dir().join(format!("tiktok-worker-installed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("data/app/com.zhiliaoapp.musically.go")).unwrap();
        fs::write(
            root.join("data/app/com.zhiliaoapp.musically.go/base.apk"),
            b"apk",
        )
        .unwrap();
        assert_eq!(
            installed_guest_path(&root, paths::APP_LITE).as_deref(),
            Some("/data/app/com.zhiliaoapp.musically.go")
        );
        assert_eq!(installed_guest_path(&root, paths::APP_REGULAR), None);
        fs::create_dir_all(root.join("data/app/com.zhiliaoapp.musically")).unwrap();
        fs::write(
            root.join("data/app/com.zhiliaoapp.musically/base.apk"),
            b"apk",
        )
        .unwrap();
        assert_eq!(
            installed_guest_path(&root, paths::APP_REGULAR).as_deref(),
            Some("/data/app/com.zhiliaoapp.musically")
        );
        fs::remove_dir_all(root.join("data/app/com.zhiliaoapp.musically")).unwrap();
        fs::write(root.join("data/app/com.zhiliaoapp.musically.apk"), b"apk").unwrap();
        assert_eq!(
            installed_guest_path(&root, paths::APP_REGULAR).as_deref(),
            Some("/data/app/com.zhiliaoapp.musically.apk")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn region_choices_map_to_sim_and_locale() {
        assert_eq!(region_args(0), (Some("id"), "id-ID"));
        assert_eq!(region_args(1), (Some("us"), "en-US"));
        assert_eq!(region_args(4), (None, "en-US"));
        assert_eq!(region_args(99), (None, "en-US"));
    }

    #[test]
    fn stop_process_pid_kills_child_processes() {
        let mut root = Command::new("sh")
            .args(["-c", "sleep 30 & echo $!; wait"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let root_pid = root.id() as i32;
        let mut line = String::new();
        std::io::BufReader::new(root.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let child_pid: i32 = line.trim().parse().unwrap();
        assert!(process_alive(root_pid));
        assert!(process_alive(child_pid));
        stop_process_pid(root_pid);
        root.wait().unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while (process_alive(root_pid) || process_alive(child_pid)) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!process_alive(root_pid));
        assert!(!process_alive(child_pid));
    }
}
