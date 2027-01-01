//! Worker thread: keeps Tinydroid warm, connects its screen socket and paints the phone.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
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
const LOG_FILE: &str = "tinydroid.log";
const MASK: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];
const TEXT_MODE_BANNER: &str = "Text mode: Tab or Y to leave";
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
    keep_warm: bool,
    idle_minutes: u32,
    idle_since: Option<Instant>,
}

struct Process {
    child: Child,
    port: u16,
}

struct Connection {
    stream: TcpStream,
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
            keep_warm: true,
            idle_minutes: 3,
            idle_since: None,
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
                    }) => {
                        if self.open(volume, keep_warm, idle_minutes, &rx) {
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
                }) => {
                    if self.open(volume, keep_warm, idle_minutes, &rx) {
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
                let alive = matches!(
                    self.process
                        .as_mut()
                        .map(|process| process.child.try_wait()),
                    Some(Ok(None))
                );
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
                    self.needs_paint = true;
                }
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
            Event::Shutdown => true,
        }
    }

    fn request_gesture(&mut self, gesture: Gesture) {
        if self.screen_ready
            && !self.status_visible
            && let Some(conn) = self.conn.as_mut()
        {
            conn.gestures.request(gesture);
        }
    }

    /// Starts Tinydroid or reconnects to the warm process. Returns true when shutdown was requested.
    fn open(
        &mut self,
        volume: f32,
        keep_warm: bool,
        idle_minutes: u32,
        rx: &Receiver<Event>,
    ) -> bool {
        self.keep_warm = keep_warm;
        self.idle_minutes = idle_minutes.clamp(1, 30);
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

        if self.process.is_some() {
            let alive = matches!(
                self.process
                    .as_mut()
                    .map(|process| process.child.try_wait()),
                Some(Ok(None))
            );
            if alive {
                let port = self.process.as_ref().map_or(0, |process| process.port);
                if let Ok((stream, pending)) = connect(port, RESUMED_CONNECT_TIMEOUT) {
                    let mut conn = Connection::new(stream, pending);
                    open_audio(self.host, &mut conn, volume);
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
                    self.host
                        .log(LogLevel::Info, &format!("Tinydroid resumed on port {port}"));
                    return false;
                }
                self.stop_process();
                self.clear_frame();
            } else {
                self.stop_process();
                self.clear_frame();
            }
        }

        self.cursor.reset();
        let data_dir = PathBuf::from(self.host.data_dir());
        let mod_dir = PathBuf::from(self.host.mod_dir());
        let Some(apk) = paths::find_apk(&data_dir, &mod_dir) else {
            self.host.log(LogLevel::Warn, "TikTok APK not found");
            let detail = [
                "Put tiktok.apk in the mod data folder:".to_string(),
                data_dir.display().to_string(),
                "Other accepted names: tiktok.xapk, tiktok.apks, tiktok.apkm.".to_string(),
            ];
            self.show_status("TikTok APK not found", &detail);
            return false;
        };
        let Some(binary) = paths::find_tinydroid(&data_dir, &mod_dir) else {
            self.host.log(LogLevel::Warn, "Tinydroid not found");
            let detail = [
                "Extract a Tinydroid release into the mod folder under tinydroid/, add tinydroid to PATH, or set TINYDROID_BIN.".to_string(),
            ];
            self.show_status("Tinydroid not found", &detail);
            return false;
        };

        let tinydroid_data = data_dir.join("tinydroid");
        if let Err(error) = fs::create_dir_all(&tinydroid_data) {
            self.host
                .log(LogLevel::Error, &format!("create data dir: {error}"));
            let detail = [
                format!("Could not create {}:", tinydroid_data.display()),
                error.to_string(),
            ];
            self.show_status("Data folder unavailable", &detail);
            return false;
        }
        let port = match free_port() {
            Ok(port) => port,
            Err(error) => {
                let detail = [format!("Could not pick a local port: {error}")];
                self.show_status("Local port unavailable", &detail);
                return false;
            }
        };
        let log_path = data_dir.join(LOG_FILE);
        let log = match open_log(&log_path) {
            Ok(file) => file,
            Err(error) => {
                let detail = [format!("Could not open {}: {error}", log_path.display())];
                self.show_status("Log file unavailable", &detail);
                return false;
            }
        };
        let log_err = match log.try_clone() {
            Ok(file) => file,
            Err(error) => {
                let detail = [format!("Could not open {}: {error}", log_path.display())];
                self.show_status("Log file unavailable", &detail);
                return false;
            }
        };

        self.show_status("TikTok", &["Starting Tinydroid...".to_string()]);
        let mut command = Command::new(&binary);
        command
            .arg("--serve")
            .arg(port.to_string())
            .arg("--net")
            .arg("--no-stats")
            .arg("--size")
            .arg(format!(
                "{}x{}",
                tinydroid::SCREEN_WIDTH,
                tinydroid::SCREEN_HEIGHT
            ))
            .arg("--dpi")
            .arg("320")
            .arg("--data")
            .arg(&tinydroid_data)
            .arg(&apk)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err));
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                self.host
                    .log(LogLevel::Error, &format!("spawn Tinydroid: {error}"));
                let detail = [error.to_string(), format!("Binary: {}", binary.display())];
                self.show_status("Tinydroid did not start", &detail);
                return false;
            }
        };
        self.host.log(
            LogLevel::Info,
            &format!("started {} on port {port}", binary.display()),
        );

        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let (stream, pending) = loop {
            if let Ok(event) = rx.try_recv() {
                match event {
                    Event::Close => {
                        stop_child(&mut child);
                        self.host.log(LogLevel::Info, "start cancelled");
                        return false;
                    }
                    Event::Shutdown => {
                        stop_child(&mut child);
                        return true;
                    }
                    _ => {}
                }
            }
            if let Ok(Some(status)) = child.try_wait() {
                let exit = describe_exit(status);
                self.host.log(LogLevel::Error, &exit);
                let detail = [exit, format!("Log: {}", log_path.display())];
                self.show_status("Tinydroid stopped", &detail);
                return false;
            }
            if let Ok(stream) = TcpStream::connect_timeout(
                &SocketAddr::from(([127, 0, 0, 1], port)),
                Duration::from_millis(100),
            ) {
                match handshake(stream, port) {
                    Ok((stream, pending)) => break (stream, pending),
                    Err(error) => {
                        stop_child(&mut child);
                        self.host
                            .log(LogLevel::Error, &format!("screen handshake: {error}"));
                        let detail = [error, format!("Log: {}", log_path.display())];
                        self.show_status("Tinydroid screen handshake failed", &detail);
                        return false;
                    }
                }
            }
            if Instant::now() >= deadline {
                stop_child(&mut child);
                self.host
                    .log(LogLevel::Error, "timed out waiting for the screen port");
                let detail = [
                    "The screen port did not open in time.".to_string(),
                    format!("Log: {}", log_path.display()),
                ];
                self.show_status("Tinydroid is not responding", &detail);
                return false;
            }
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(Event::Close) => {
                    stop_child(&mut child);
                    self.host.log(LogLevel::Info, "start cancelled");
                    return false;
                }
                Ok(Event::Shutdown) => {
                    stop_child(&mut child);
                    return true;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    stop_child(&mut child);
                    return true;
                }
            }
        };

        let mut conn = Connection::new(stream, pending);
        open_audio(self.host, &mut conn, volume);
        self.process = Some(Process { child, port });
        self.conn = Some(conn);
        self.screen_ready = false;
        self.status_visible = true;
        self.needs_paint = false;
        self.host
            .log(LogLevel::Info, &format!("screen connected on port {port}"));
        false
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let status = match self.process.as_mut() {
            Some(process) => Some(process.child.try_wait()),
            None => None,
        };
        if let Some(result) = status {
            match result {
                Ok(Some(status)) => {
                    let active = self.conn.is_some();
                    let exit = describe_exit(status);
                    self.disconnect();
                    self.stop_process();
                    if active {
                        self.host.log(LogLevel::Warn, &exit);
                        let detail = [exit, self.log_line()];
                        self.show_status("Tinydroid stopped", &detail);
                    } else {
                        self.clear_frame();
                    }
                    return;
                }
                Err(error) => {
                    let active = self.conn.is_some();
                    let exit = format!("Waiting for Tinydroid failed: {error}");
                    self.disconnect();
                    self.stop_process();
                    if active {
                        self.host.log(LogLevel::Warn, &exit);
                        let detail = [exit, self.log_line()];
                        self.show_status("Tinydroid stopped", &detail);
                    } else {
                        self.clear_frame();
                    }
                    return;
                }
                Ok(None) => {}
            }
        }

        if self.conn.is_some() {
            let poll = {
                let conn = self.conn.as_mut().expect("checked above");
                conn.poll(self.host, &mut self.fb, now)
            };
            if let Some(end) = poll.ended {
                self.disconnect();
                self.stop_process();
                let log_line = self.log_line();
                match end {
                    End::Disconnected => {
                        self.host.log(LogLevel::Warn, "screen connection closed");
                        let detail = ["The screen connection closed.".to_string(), log_line];
                        self.show_status("Tinydroid disconnected", &detail);
                    }
                    End::Protocol(text) => {
                        self.host.log(LogLevel::Error, &text);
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
                self.host
                    .log(LogLevel::Info, "Tinydroid stopped after idle timeout");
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
            if conn.gestures.active() {
                let (x, y) = self.cursor.position();
                let cancel = tinydroid::touch(TouchPhase::Cancel, u32::from(x), u32::from(y));
                send_text(&mut conn.stream, &mut conn.out, &cancel);
            }
            send_key(&mut conn, tinydroid::KEYCODE_MEDIA_PAUSE);
            if let Some(handle) = conn.audio.take() {
                self.host.audio().stream_close(handle);
            }
            let _ = conn.stream.shutdown(Shutdown::Both);
        }
    }

    fn stop_process(&mut self) {
        if let Some(mut process) = self.process.take() {
            stop_child(&mut process.child);
            self.host.log(LogLevel::Info, "Tinydroid stopped");
        }
        self.idle_since = None;
    }

    fn shutdown(&mut self) {
        self.disconnect();
        self.stop_process();
        self.clear_frame();
    }

    fn log_line(&self) -> String {
        format!(
            "Log: {}",
            PathBuf::from(self.host.data_dir()).join(LOG_FILE).display()
        )
    }
}

impl Connection {
    fn new(stream: TcpStream, pending: Vec<u8>) -> Self {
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
                    }
                    // The server counts one picture in flight until the viewer acknowledges it.
                    send_text(&mut self.stream, &mut self.out, "ok");
                }
                Ok(Some(WsEvent::Text)) | Ok(Some(WsEvent::Pong)) => {}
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
    ended: Option<End>,
}

enum End {
    Disconnected,
    Protocol(String),
}

fn open_audio(host: Host, conn: &mut Connection, volume: f32) {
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
        None => host.log(
            LogLevel::Warn,
            "audio stream unavailable; continuing without sound",
        ),
    }
}

fn send_text(stream: &mut TcpStream, out: &mut Vec<u8>, text: &str) {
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

fn connect(port: u16, wait: Duration) -> Result<(TcpStream, Vec<u8>), String> {
    let deadline = Instant::now() + wait;
    loop {
        match TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(100),
        ) {
            Ok(stream) => return handshake(stream, port),
            Err(error) => {
                if Instant::now() >= deadline {
                    return Err(error.to_string());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
}

fn free_port() -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    Ok(listener.local_addr()?.port())
}

fn open_log(path: &std::path::Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

fn handshake(mut stream: TcpStream, port: u16) -> Result<(TcpStream, Vec<u8>), String> {
    stream
        .set_nodelay(true)
        .map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(WRITE_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let host = format!("127.0.0.1:{port}");
    let request = ws::handshake_request(&host, ws::CLIENT_KEY);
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

fn stop_child(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    // Tinydroid can start helper programs; its own process group lets one kill reach them.
    #[cfg(unix)]
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn describe_exit(status: ExitStatus) -> String {
    if let Some(code) = status.code() {
        return format!("Tinydroid exited with code {code}.");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return format!("Tinydroid was stopped by signal {signal}.");
        }
    }
    "Tinydroid exited.".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;

    #[test]
    fn stop_child_kills_the_process_group() {
        let mut child = Command::new("sh")
            .arg("-c")
            .arg("sleep 30")
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        stop_child(&mut child);
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ESRCH)
        );
    }
}
