// Minimal hand-rolled JSON helpers.
//
// We do NOT use serde or any crate. We only need to:
//   * parse a small set of well-known shapes from docker/podman responses
//   * emit a fixed-shape stats object
//
// For parsing, we use a tiny streaming scanner that finds the next scalar
// (string / number / bool / null) or object/array start, and exposes
// helpers to find a value by key inside an object, and to walk arrays.
pub fn quote_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(any(unix, test))]
mod parser {
    use std::io;

    #[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Object,
    Array,
    String,
    Number,
    Bool,
    Null,
}

#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

pub fn classify(src: &[u8], start: usize) -> Option<Span> {
    let i = skip_ws(src, start)?;
    let b = *src.get(i)?;
    let s = match b {
        b'{' => scan_object(src, i)?,
        b'[' => scan_array(src, i)?,
        b'"' => scan_string(src, i)?,
        b't' | b'f' => scan_bool(src, i)?,
        b'n' => scan_null(src, i)?,
        b'-' | b'0'..=b'9' => scan_number(src, i)?,
        _ => return None,
    };
    Some(s)
}

    fn scan_object(src: &[u8], start: usize) -> Option<Span> {
        // start points at '{'. We return a span whose end is just past the
        // matching '}'.
        let mut depth = 0i32;
        let mut i = start;
        let mut in_str = false;
        let mut esc = false;
        while let Some(&c) = src.get(i) {
            if in_str {
                if esc {
                    esc = false;
                } else if c == b'\\' {
                    esc = true;
                } else if c == b'"' {
                    in_str = false;
                }
            } else {
                match c {
                    b'"' => in_str = true,
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(Span {
                                start,
                                end: i + 1,
                                kind: Kind::Object,
                            });
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        None
    }

    fn scan_array(src: &[u8], start: usize) -> Option<Span> {
        let mut depth = 0i32;
        let mut i = start;
        let mut in_str = false;
        let mut esc = false;
        while let Some(&c) = src.get(i) {
            if in_str {
                if esc {
                    esc = false;
                } else if c == b'\\' {
                    esc = true;
                } else if c == b'"' {
                    in_str = false;
                }
            } else {
                match c {
                    b'"' => in_str = true,
                    b'[' => depth += 1,
                    b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(Span {
                                start,
                                end: i + 1,
                                kind: Kind::Array,
                            });
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        None
    }

    fn scan_string(src: &[u8], start: usize) -> Option<Span> {
        debug_assert_eq!(src.get(start), Some(&b'"'));
        let mut i = start.checked_add(1)?;
        let mut esc = false;
        while let Some(&c) = src.get(i) {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                return Some(Span {
                    start,
                    end: i + 1,
                    kind: Kind::String,
                });
            }
            i += 1;
        }
        None
    }

    fn scan_bool(src: &[u8], start: usize) -> Option<Span> {
        let rest = src.get(start..)?;
        if rest.starts_with(b"true") {
            Some(Span {
                start,
                end: start + 4,
                kind: Kind::Bool,
            })
        } else if rest.starts_with(b"false") {
            Some(Span {
                start,
                end: start + 5,
                kind: Kind::Bool,
            })
        } else {
            None
        }
    }

    fn scan_null(src: &[u8], start: usize) -> Option<Span> {
        let rest = src.get(start..)?;
        if rest.starts_with(b"null") {
            Some(Span {
                start,
                end: start + 4,
                kind: Kind::Null,
            })
        } else {
            None
        }
    }

    fn scan_number(src: &[u8], start: usize) -> Option<Span> {
        let mut i = start;
        if src.get(i) == Some(&b'-') {
            i += 1;
        }
        while let Some(&c) = src.get(i) {
            match c {
                b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-' => i += 1,
                _ => break,
            }
        }
        if i == start || (i == start + 1 && src.get(start) == Some(&b'-')) {
            return None;
        }
        Some(Span {
            start,
            end: i,
            kind: Kind::Number,
        })
    }

    fn skip_ws(src: &[u8], mut i: usize) -> Option<usize> {
        while let Some(&b) = src.get(i) {
            match b {
                b' ' | b'\t' | b'\n' | b'\r' => i += 1,
                _ => return Some(i),
            }
        }
        None
    }

    pub fn span_bytes(src: &[u8], s: Span) -> Option<&[u8]> {
        src.get(s.start..s.end)
    }

    fn inner_bytes(src: &[u8], s: Span) -> Option<&[u8]> {
        let start = s.start.checked_add(1)?;
        let end = s.end.checked_sub(1)?;
        src.get(start..end)
    }

    // Find the value span for `key` inside the object whose span is `obj`.
    // Returns None if the key is absent or the JSON is malformed.
    pub fn object_get(src: &[u8], obj: Span, key: &str) -> Option<Span> {
        debug_assert_eq!(obj.kind, Kind::Object);
        let body = inner_bytes(src, obj)?;
        let base = obj.start + 1;
        let mut i = 0;
        while i < body.len() {
            let k = classify(body, i)?;
            if k.kind != Kind::String {
                return None;
            }
            let name = unquote(body.get(k.start..k.end)?).ok()?;
            i = skip_ws(body, k.end)?;
            if body.get(i)? != &b':' {
                return None;
            }
            i = skip_ws(body, i + 1)?;
            let v = classify(body, i)?;
            if name == key {
                return Some(Span {
                    start: base + v.start,
                    end: base + v.end,
                    kind: v.kind,
                });
            }
            i = skip_ws(body, v.end)?;
            if body.get(i) == Some(&b',') {
                i = skip_ws(body, i + 1)?;
            }
        }
        None
    }

    pub fn object_iter(src: &[u8], obj: Span, mut f: impl FnMut(Span, Span) -> bool) {
        if obj.kind != Kind::Object {
            return;
        }
        let Some(body) = inner_bytes(src, obj) else {
            return;
        };
        let base = obj.start + 1;
        let mut i = 0;
        while let Some(start) = skip_ws(body, i) {
            let Some(k) = classify(body, start) else {
                break;
            };
            if k.kind != Kind::String {
                break;
            }
            let Some(colon) = skip_ws(body, k.end) else {
                break;
            };
            if body.get(colon) != Some(&b':') {
                break;
            }
            let Some(vstart) = skip_ws(body, colon + 1) else {
                break;
            };
            let Some(v) = classify(body, vstart) else {
                break;
            };
            let key_abs = Span {
                start: base + k.start,
                end: base + k.end,
                kind: k.kind,
            };
            let val_abs = Span {
                start: base + v.start,
                end: base + v.end,
                kind: v.kind,
            };
            if !f(key_abs, val_abs) {
                return;
            }
            i = skip_ws(body, v.end).unwrap_or(v.end);
            if body.get(i) == Some(&b',') {
                i += 1;
            }
        }
    }

    pub fn array_iter(src: &[u8], arr: Span, mut f: impl FnMut(Span) -> bool) {
        debug_assert_eq!(arr.kind, Kind::Array);
        let Some(body) = inner_bytes(src, arr) else {
            return;
        };
        let base = arr.start + 1;
        let mut i = 0;
        while let Some(start) = skip_ws(body, i) {
            let Some(s) = classify(body, start) else {
                break;
            };
            if !f(Span {
                start: base + s.start,
                end: base + s.end,
                kind: s.kind,
            }) {
                return;
            }
            i = skip_ws(body, s.end).unwrap_or(s.end);
            if body.get(i) == Some(&b',') {
                i += 1;
            }
        }
    }

    pub fn as_str(src: &[u8], s: Span) -> Option<&str> {
        if s.kind != Kind::String {
            return None;
        }
        std::str::from_utf8(inner_bytes(src, s)?).ok()
    }

    pub fn unquote(raw: &[u8]) -> io::Result<String> {
        let Some(bytes) = raw
            .len()
            .checked_sub(1)
            .and_then(|end| raw.get(1..end))
            .filter(|_| raw.first() == Some(&b'"') && raw.last() == Some(&b'"'))
        else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid quoted string",
            ));
        };
        let mut out = String::with_capacity(bytes.len());
        let mut i = 0;
        while let Some(&c) = bytes.get(i) {
            if c == b'\\' {
                let esc = *bytes
                    .get(i + 1)
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad escape"))?;
                let ch = match esc {
                    b'"' => '"',
                    b'\\' => '\\',
                    b'/' => '/',
                    b'n' => '\n',
                    b't' => '\t',
                    b'r' => '\r',
                    b'b' => '\u{08}',
                    b'f' => '\u{0C}',
                    b'u' => {
                        let hex_bytes = i
                            .checked_add(6)
                            .and_then(|end| bytes.get(i + 2..end))
                            .ok_or_else(|| {
                                io::Error::new(io::ErrorKind::InvalidData, "bad unicode")
                            })?;
                        let hex = std::str::from_utf8(hex_bytes)
                            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                        let cp = u32::from_str_radix(hex, 16)
                            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                        i += 4;
                        char::from_u32(cp).unwrap_or('\u{FFFD}')
                    }
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "unknown escape",
                        ));
                    }
                };
                out.push(ch);
                i += 2;
            } else {
                out.push(c as char);
                i += 1;
            }
        }
        Ok(out)
    }

    pub fn parse_f64(s: &[u8]) -> Option<f64> {
        std::str::from_utf8(s).ok()?.parse().ok()
    }
}

#[cfg(any(unix, test))]
pub use parser::*;
