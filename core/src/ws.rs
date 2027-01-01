//! Minimal RFC 6455 client codec for Tinydroid's local screen socket.

const OP_CONTINUATION: u8 = 0;
pub const OP_TEXT: u8 = 1;
pub const OP_BINARY: u8 = 2;
pub const OP_CLOSE: u8 = 8;
pub const OP_PING: u8 = 9;
pub const OP_PONG: u8 = 10;

/// Cap matches the largest reassembled message a phone screen update can reach.
const MAX_MESSAGE: usize = 8 << 20;

/// Example key from RFC 6455; the local server only checks that the header exists.
pub const CLIENT_KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Text,
    Binary,
    Ping,
    Pong,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Malformed,
    TooLarge,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed => f.write_str("malformed WebSocket frame"),
            Self::TooLarge => f.write_str("WebSocket message too large"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Message,
    Control,
}

/// Incremental frame decoder. Payload stays in the decoder until the next call.
pub struct Decoder {
    raw: Vec<u8>,
    message: Vec<u8>,
    control: Vec<u8>,
    message_op: Option<u8>,
    last: Option<Source>,
}

impl Decoder {
    pub fn new() -> Self {
        Self {
            raw: Vec::new(),
            message: Vec::new(),
            control: Vec::new(),
            message_op: None,
            last: None,
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.raw.extend_from_slice(bytes);
    }

    /// Valid after `next_event` returns `Some`: text or binary in the message buffer,
    /// control frames in the control buffer.
    pub fn payload(&self) -> &[u8] {
        match self.last {
            Some(Source::Message) => &self.message,
            Some(Source::Control) => &self.control,
            None => &[],
        }
    }

    pub fn next_event(&mut self) -> Result<Option<Event>, Error> {
        loop {
            let Some((fin, op, header, len)) = self.frame_header()? else {
                return Ok(None);
            };
            let total = header + len;
            if op >= 8 {
                if !fin || len > 125 {
                    return Err(Error::Malformed);
                }
                self.control.clear();
                self.control.extend_from_slice(&self.raw[header..total]);
                self.raw.drain(..total);
                self.last = Some(Source::Control);
                return Ok(Some(match op {
                    OP_PING => Event::Ping,
                    OP_PONG => Event::Pong,
                    OP_CLOSE => Event::Close,
                    _ => return Err(Error::Malformed),
                }));
            }
            match op {
                OP_TEXT | OP_BINARY => {
                    if self.message_op.is_some() {
                        return Err(Error::Malformed);
                    }
                    self.message.clear();
                    self.message.extend_from_slice(&self.raw[header..total]);
                    self.raw.drain(..total);
                    if fin {
                        self.last = Some(Source::Message);
                        return Ok(Some(if op == OP_TEXT {
                            Event::Text
                        } else {
                            Event::Binary
                        }));
                    }
                    self.message_op = Some(op);
                }
                OP_CONTINUATION => {
                    let Some(start) = self.message_op else {
                        return Err(Error::Malformed);
                    };
                    if self.message.len() + len > MAX_MESSAGE {
                        return Err(Error::TooLarge);
                    }
                    self.message.extend_from_slice(&self.raw[header..total]);
                    self.raw.drain(..total);
                    if fin {
                        self.message_op = None;
                        self.last = Some(Source::Message);
                        return Ok(Some(if start == OP_TEXT {
                            Event::Text
                        } else {
                            Event::Binary
                        }));
                    }
                }
                _ => return Err(Error::Malformed),
            }
        }
    }

    /// Returns `(fin, opcode, header length, payload length)` once the full frame is buffered.
    fn frame_header(&self) -> Result<Option<(bool, u8, usize, usize)>, Error> {
        let raw = &self.raw;
        if raw.len() < 2 {
            return Ok(None);
        }
        if raw[1] & 0x80 != 0 {
            return Err(Error::Malformed);
        }
        let fin = raw[0] & 0x80 != 0;
        let op = raw[0] & 0x0f;
        let (len, header) = match (raw[1] & 0x7f) as usize {
            n @ 0..=125 => (n, 2),
            126 => {
                if raw.len() < 4 {
                    return Ok(None);
                }
                (usize::from(u16::from_be_bytes([raw[2], raw[3]])), 4)
            }
            _ => {
                if raw.len() < 10 {
                    return Ok(None);
                }
                let n = u64::from_be_bytes(raw[2..10].try_into().unwrap());
                (usize::try_from(n).map_err(|_| Error::TooLarge)?, 10)
            }
        };
        if len > MAX_MESSAGE {
            return Err(Error::TooLarge);
        }
        if raw.len() < header + len {
            return Ok(None);
        }
        Ok(Some((fin, op, header, len)))
    }
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

/// Appends one masked client frame. Client frames always carry a mask key.
pub fn encode_client_frame(opcode: u8, payload: &[u8], mask: [u8; 4], out: &mut Vec<u8>) {
    out.push(0x80 | (opcode & 0x0f));
    let len = payload.len();
    if len < 126 {
        out.push(0x80 | len as u8);
    } else if len <= u16::MAX as usize {
        out.push(0x80 | 126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(0x80 | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(&mask);
    out.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
}

pub fn handshake_request(host: &str, key: &str) -> String {
    format!(
        "GET /ws HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
}

pub fn handshake_ok(response: &[u8]) -> bool {
    let head = String::from_utf8_lossy(response);
    head.lines()
        .next()
        .is_some_and(|line| line.starts_with("HTTP/1.1 101") || line.starts_with("HTTP/1.0 101"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(fin: bool, opcode: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![(if fin { 0x80 } else { 0 }) | opcode];
        if payload.len() < 126 {
            out.push(payload.len() as u8);
        } else {
            out.push(126);
            out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        }
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn reads_text_and_binary_payloads() {
        let mut d = Decoder::new();
        d.feed(&frame(true, OP_TEXT, b"fps 60"));
        assert_eq!(d.next_event(), Ok(Some(Event::Text)));
        assert_eq!(d.payload(), b"fps 60");
        d.feed(&frame(true, OP_BINARY, &[1, 2, 3, 4]));
        assert_eq!(d.next_event(), Ok(Some(Event::Binary)));
        assert_eq!(d.payload(), &[1, 2, 3, 4]);
        assert_eq!(d.next_event(), Ok(None));
    }

    #[test]
    fn reassembles_fragments_with_interleaved_ping() {
        let mut d = Decoder::new();
        let mut bytes = frame(false, OP_BINARY, b"first ");
        bytes.extend_from_slice(&frame(true, OP_PING, b"hi"));
        bytes.extend_from_slice(&frame(false, OP_CONTINUATION, b"second "));
        bytes.extend_from_slice(&frame(true, OP_CONTINUATION, b"third"));
        d.feed(&bytes);
        assert_eq!(d.next_event(), Ok(Some(Event::Ping)));
        assert_eq!(d.payload(), b"hi");
        assert_eq!(d.next_event(), Ok(Some(Event::Binary)));
        assert_eq!(d.payload(), b"first second third");
    }

    #[test]
    fn rejects_masked_and_stray_continuation() {
        let mut d = Decoder::new();
        d.feed(&[0x81, 0x80 | 3, 0, 0, 0, 0, 0x41, 0x42, 0x43]);
        assert_eq!(d.next_event(), Err(Error::Malformed));

        let mut d = Decoder::new();
        d.feed(&frame(true, OP_CONTINUATION, b"x"));
        assert_eq!(d.next_event(), Err(Error::Malformed));
    }

    #[test]
    fn handles_extended_lengths() {
        let payload = vec![7u8; 300];
        let mut d = Decoder::new();
        d.feed(&frame(true, OP_BINARY, &payload));
        assert_eq!(d.next_event(), Ok(Some(Event::Binary)));
        assert_eq!(d.payload(), payload.as_slice());

        let mut raw = vec![0x82, 126];
        raw.extend_from_slice(&300u16.to_be_bytes());
        raw.extend_from_slice(&payload);
        let mut d = Decoder::new();
        d.feed(&raw);
        assert_eq!(d.next_event(), Ok(Some(Event::Binary)));
        assert_eq!(d.payload().len(), 300);

        let mut encoded = Vec::new();
        encode_client_frame(OP_BINARY, &payload, [0; 4], &mut encoded);
        assert_eq!(&encoded[..4], &[0x82, 0x80 | 126, 0x01, 0x2c]);
    }

    #[test]
    fn encodes_masked_client_frame() {
        let mut out = Vec::new();
        encode_client_frame(OP_TEXT, b"ok", [1, 2, 3, 4], &mut out);
        assert_eq!(out, vec![0x81, 0x82, 1, 2, 3, 4, b'o' ^ 1, b'k' ^ 2]);
    }

    #[test]
    fn handshake_headers_match_the_server_check() {
        let req = handshake_request("127.0.0.1:8080", CLIENT_KEY);
        assert!(req.starts_with("GET /ws HTTP/1.1\r\n"));
        assert!(req.contains("Host: 127.0.0.1:8080\r\n"));
        assert!(req.contains("Origin: http://127.0.0.1:8080\r\n"));
        assert!(handshake_ok(b"HTTP/1.1 101 Switching Protocols\r\n\r\n"));
        assert!(!handshake_ok(b"HTTP/1.1 404 Not Found\r\n\r\n"));
    }
}
