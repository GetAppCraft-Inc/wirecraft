//! Protobuf messages as text: one line per field with its number, type and value.

use std::fmt::Write;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;

/// Longer byte fields are cut; the Hex view has all of it.
const BYTES_SHOWN: usize = 64;

/// The text for what `wirecraft_core::grpc::decode_body` returns.
pub fn text(v: &Value) -> String {
    let mut s = String::new();
    if let Some(e) = v["error"].as_str() {
        let _ = writeln!(s, "Can't be decoded: {e}");
    }
    let messages = v["messages"].as_array().map_or(&[][..], |m| m);
    for (i, m) in messages.iter().enumerate() {
        if i > 0 {
            s.push('\n');
        }
        let _ = write!(s, "Message {}", i + 1);
        if let Some(n) = m["size"].as_u64() {
            let _ = write!(s, ", {n} bytes");
        }
        if m["compressed"] == true {
            s.push_str(", compressed");
        }
        // a .proto file knows it: names instead of numbers, and nothing to guess
        if let Some(t) = m["type"].as_str() {
            let _ = writeln!(s, ", {t}\n{}", serde_json::to_string_pretty(&m["json"]).unwrap_or_default());
            if let Some(n) = m["unknown"].as_u64().filter(|n| *n > 0) {
                let _ = writeln!(s, "{n} field{} not in the .proto file", if n == 1 { " is" } else { "s are" });
            }
            continue;
        }
        s.push('\n');
        if let Some(e) = m["error"].as_str() {
            let _ = writeln!(s, "  Can't be decoded: {e}");
        }
        if let Some(h) = m["hex"].as_str() {
            let _ = writeln!(s, "  {h}");
        }
        fields(&m["fields"], 1, &mut s);
    }
    if let Some(t) = v["trailers"].as_object() {
        s.push_str("\nTrailers\n");
        for (k, v) in t {
            let _ = writeln!(s, "  {k}: {}", v.as_str().unwrap_or(""));
        }
    }
    s
}

fn fields(v: &Value, depth: usize, s: &mut String) {
    for f in v.as_array().into_iter().flatten() {
        // bits that make a sensible decimal number are far more likely one than an integer
        let decimal = ["double", "float"].into_iter().find(|k| !f[*k].is_null());
        let (kind, value) = match decimal {
            Some(k) => (k, &f[k]),
            None => (f["type"].as_str().or(f["wire"].as_str()).unwrap_or(""), &f["value"]),
        };
        let _ = write!(s, "{:1$}{2}: {kind}", "", depth * 2, f["no"]);
        match kind {
            "message" => {
                s.push('\n');
                fields(value, depth + 1, s);
                continue;
            }
            "bytes" => {
                let b = STANDARD.decode(value.as_str().unwrap_or("")).unwrap_or_default();
                for x in b.iter().take(BYTES_SHOWN) {
                    let _ = write!(s, " {x:02x}");
                }
                if b.len() > BYTES_SHOWN {
                    let _ = write!(s, " … ({} bytes)", b.len());
                }
            }
            _ => {
                let _ = write!(s, " {value}");
            }
        }
        // without the .proto file the type is a guess, so the other readings are given too
        let mut other = ["int64", "sint", "packed"].iter().filter(|k| !f[**k].is_null()).map(|k| format!("{k} {}", f[*k])).collect::<Vec<_>>();
        if decimal.is_some() {
            other.push(format!("integer {}", f["value"]));
        }
        if !other.is_empty() {
            let _ = write!(s, "  (or {})", other.join(", "));
        }
        s.push('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_numbered_and_nested() {
        let body = b"\0\0\0\0\x1d\x08\x96\x01\x12\x07testing\x1a\x0b\x08\x03\x11\0\0\0\0\0\0\xf8\x3f\x22\x02\xff\xad";
        let v = wirecraft_core::grpc::decode_body(body, "application/grpc", None).unwrap();
        let expected = "Message 1, 29 bytes\n  1: varint 150  (or sint 75)\n  2: string \"testing\"\n  3: message\n    1: varint 3  (or sint -2)\n    2: double 1.5  (or integer 4609434218613702656)\n  4: bytes ff ad\n";
        assert_eq!(text(&v), expected);
    }

    #[test]
    fn a_known_message_is_shown_by_name() {
        let v = serde_json::json!({ "messages": [{ "size": 3, "type": "demo.User", "json": { "id": 7 }, "unknown": 1, "fields": [] }] });
        assert_eq!(text(&v), "Message 1, 3 bytes, demo.User\n{\n  \"id\": 7\n}\n1 field is not in the .proto file\n");
    }

    #[test]
    fn broken_frames_say_why() {
        let v = wirecraft_core::grpc::decode_body(b"\0\0\0\0\x09ab", "application/grpc", None).unwrap();
        assert!(text(&v).contains("Can't be decoded: frame says 9 bytes, 2 present"));
    }
}
