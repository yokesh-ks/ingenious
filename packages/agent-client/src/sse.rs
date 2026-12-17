//! An incremental Server-Sent Events parser (the WHATWG event stream
//! format): bytes in, whole frames out, however the bytes were split.

/// One dispatched event: its `id`, `event` name and joined `data` lines.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Frame {
    pub id: Option<String>,
    pub event: Option<String>,
    pub data: String,
}

/// Collects bytes into lines and lines into [`Frame`]s.
#[derive(Debug, Default)]
pub struct SseParser {
    buffer: Vec<u8>,
    /// A `\r` ended the last line, so a `\n` that follows belongs to it.
    after_cr: bool,
    id: Option<String>,
    event: Option<String>,
    data: String,
    has_data: bool,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `bytes` and returns the frames they complete.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Frame> {
        let mut frames = Vec::new();
        for &byte in bytes {
            if self.after_cr {
                self.after_cr = false;
                if byte == b'\n' {
                    continue;
                }
            }
            match byte {
                b'\n' | b'\r' => {
                    self.after_cr = byte == b'\r';
                    let line = std::mem::take(&mut self.buffer);
                    if let Some(frame) = self.line(&String::from_utf8_lossy(&line)) {
                        frames.push(frame);
                    }
                }
                _ => self.buffer.push(byte),
            }
        }
        frames
    }

    fn line(&mut self, line: &str) -> Option<Frame> {
        if line.is_empty() {
            return self.dispatch();
        }
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "data" => {
                if self.has_data {
                    self.data.push('\n');
                }
                self.data.push_str(value);
                self.has_data = true;
            }
            "event" => self.event = Some(value.to_string()),
            "id" if !value.contains('\0') => self.id = Some(value.to_string()),
            _ => {}
        }
        None
    }

    fn dispatch(&mut self) -> Option<Frame> {
        let event = self.event.take();
        if !std::mem::take(&mut self.has_data) {
            return None;
        }
        Some(Frame {
            id: self.id.clone(),
            event,
            data: std::mem::take(&mut self.data),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_dispatched_on_the_blank_line() {
        let mut parser = SseParser::new();
        assert!(
            parser
                .feed(b"id: 4\nevent: text_delta\ndata: {}")
                .is_empty()
        );
        let frames = parser.feed(b"\n\n");
        assert_eq!(
            frames,
            vec![Frame {
                id: Some("4".into()),
                event: Some("text_delta".into()),
                data: "{}".into()
            }]
        );
    }

    #[test]
    fn splits_anywhere_and_any_line_ending_give_the_same_frames() {
        let stream = b": keep-alive\r\n\r\nid: 1\r\ndata: a\r\ndata:b\r\r\nid: 2\ndata: c\n\n";
        let whole = SseParser::new().feed(stream);
        assert_eq!(whole.len(), 2);
        assert_eq!(whole[0].data, "a\nb");
        assert_eq!(whole[1].id.as_deref(), Some("2"));
        for size in 1..stream.len() {
            let mut parser = SseParser::new();
            let mut frames = Vec::new();
            for piece in stream.chunks(size) {
                frames.extend(parser.feed(piece));
            }
            assert_eq!(frames, whole, "split every {size} bytes");
        }
    }

    #[test]
    fn comments_and_empty_events_send_nothing() {
        let mut parser = SseParser::new();
        assert!(parser.feed(b": keep-alive\n\nevent: x\n\n").is_empty());
        // The id carries over to the next frame, as in a browser.
        let frames = parser.feed(b"id: 9\n\ndata: y\n\n");
        assert_eq!(frames[0].id.as_deref(), Some("9"));
        assert_eq!(frames[0].event, None);
    }

    #[test]
    fn a_multibyte_character_split_across_chunks_survives() {
        let bytes = "data: நன்றி\n\n".as_bytes();
        let mut parser = SseParser::new();
        let mut frames = parser.feed(&bytes[..9]);
        frames.extend(parser.feed(&bytes[9..]));
        assert_eq!(frames[0].data, "நன்றி");
    }
}
