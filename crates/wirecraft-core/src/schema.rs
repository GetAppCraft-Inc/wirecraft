//! .proto files: which message a gRPC call carries, and its fields by name.

use std::path::{Path, PathBuf};

pub use prost_reflect::MessageDescriptor;
use prost_reflect::{DescriptorPool, DynamicMessage, SerializeOptions};
use serde_json::Value;

/// A folder picked by mistake (a home folder, say) must not keep the disk busy for minutes.
const MAX_FILES: usize = 5_000;
const MAX_DEPTH: usize = 16;

/// What was found in one of the folders or files.
#[derive(Debug, Clone, Default)]
pub struct Source {
    pub path: PathBuf,
    pub messages: usize,
    pub services: usize,
    /// Files that couldn't be read, and why. The others work all the same.
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Schemas {
    pools: Vec<DescriptorPool>,
    pub sources: Vec<Source>,
}

impl Schemas {
    /// Blocking. Each path is a folder, whose files import each other relative to it, or a single file.
    pub fn load(paths: &[PathBuf]) -> Self {
        let mut s = Self::default();
        for path in paths {
            let (pool, source) = read(path);
            s.pools.push(pool);
            s.sources.push(source);
        }
        s
    }

    /// Request and response type of the call at `/package.Service/Method`.
    pub fn call(&self, path: &str) -> Option<(MessageDescriptor, MessageDescriptor)> {
        let mut parts = path.split(['?', '#']).next()?.rsplit('/');
        let (method, service) = (parts.next()?, parts.next()?);
        let service = self.pools.iter().find_map(|p| p.get_service_by_name(service))?;
        let m = service.methods().find(|m| m.name() == method)?;
        Some((m.input(), m.output()))
    }

    /// The type a content type names, as in `application/x-protobuf; messageType="demo.User"`.
    pub fn named(&self, content_type: &str) -> Option<MessageDescriptor> {
        let name = content_type.split(';').skip(1).filter_map(|p| p.split_once('=')).find(|(k, _)| ["messagetype", "message", "proto"].contains(&k.trim().to_ascii_lowercase().as_str()))?.1;
        let name = name.trim().trim_matches('"');
        self.pools.iter().find_map(|p| p.get_message_by_name(name))
    }
}

/// The message as JSON and how many of its fields the schema doesn't know; `None` if it isn't of this type.
pub(crate) fn decode(d: &MessageDescriptor, data: &[u8]) -> Option<(Value, usize)> {
    let m = DynamicMessage::decode(d.clone(), data).ok()?;
    let names = SerializeOptions::new().use_proto_field_name(true).stringify_64_bit_integers(false);
    let json = m.serialize_with_options(serde_json::value::Serializer, &names).ok()?;
    Some((json, m.unknown_fields().count()))
}

fn read(path: &Path) -> (DescriptorPool, Source) {
    let mut source = Source { path: path.to_path_buf(), ..Default::default() };
    let mut files = vec![];
    let root = if path.is_dir() {
        find(path, 0, &mut files);
        files.sort();
        path
    } else {
        files.push(path.to_path_buf());
        path.parent().unwrap_or(path)
    };
    if !path.exists() {
        source.errors.push("It no longer exists".into());
        return (DescriptorPool::new(), source);
    }
    if files.is_empty() {
        source.errors.push("There are no .proto files in it".into());
    }
    let mut compiler = match protox::Compiler::new([root]) {
        Ok(c) => c,
        Err(e) => {
            source.errors.push(e.to_string());
            return (DescriptorPool::new(), source);
        }
    };
    compiler.include_imports(true);
    for f in &files {
        if let Err(e) = compiler.open_file(f) {
            let shown = f.strip_prefix(root).unwrap_or(f).display().to_string();
            let e = e.to_string();
            source.errors.push(if e.contains(&shown) { e } else { format!("{shown}: {e}") });
        }
    }
    let pool = compiler.descriptor_pool();
    source.messages = pool.all_messages().filter(|m| !m.is_map_entry() && m.package_name() != "google.protobuf").count();
    source.services = pool.services().count();
    (pool, source)
}

fn find(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if out.len() >= MAX_FILES {
            return;
        }
        let hidden = e.file_name().to_string_lossy().starts_with('.') || e.file_name() == "node_modules";
        if kind.is_dir() && !hidden && depth < MAX_DEPTH {
            find(&e.path(), depth + 1, out);
        } else if kind.is_file() && e.path().extension().is_some_and(|x| x == "proto") {
            out.push(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wirecraft-proto-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            let f = dir.join(f);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        }
        dir
    }

    const TYPES: &str = "syntax = \"proto3\"; package demo; enum Kind { NONE = 0; OWL = 1; } message User { int64 user_id = 1; string name = 2; Kind kind = 3; }";
    const API: &str = "syntax = \"proto3\"; package demo; import \"common/types.proto\"; import \"google/protobuf/timestamp.proto\"; message Ask { string name = 1; google.protobuf.Timestamp at = 2; } service Users { rpc Get(Ask) returns (User); }";

    #[test]
    fn a_call_is_decoded_by_name() {
        let dir = folder("ok", &[("common/types.proto", TYPES), ("api.proto", API), ("broken.proto", "message {")]);
        let s = Schemas::load(std::slice::from_ref(&dir));
        let src = &s.sources[0];
        // one broken file doesn't take the others with it
        assert_eq!((src.messages, src.services, src.errors.len()), (2, 1, 1), "{:?}", src.errors);
        assert!(src.errors[0].contains("broken.proto"));
        let (ask, user) = s.call("/prefix/demo.Users/Get?x=1").unwrap();
        assert_eq!((ask.full_name(), user.full_name()), ("demo.Ask", "demo.User"));
        assert!(s.call("/demo.Users/Nope").is_none() && s.call("/").is_none());

        // user_id 7, name "Ada", kind OWL, and a field 9 that the schema doesn't have
        let body = b"\x08\x07\x12\x03Ada\x18\x01\x48\x05";
        let mut framed = vec![0, 0, 0, 0, body.len() as u8];
        framed.extend(body);
        let v = crate::grpc::decode_body_as(&framed, "application/grpc", None, Some(&user)).unwrap();
        let m = &v["messages"][0];
        assert_eq!(m["json"], serde_json::json!({ "user_id": 7, "name": "Ada", "kind": "OWL" }));
        assert_eq!((m["type"].as_str(), m["unknown"].as_u64()), (Some("demo.User"), Some(1)));
        assert!(s.named("application/x-protobuf; messageType=\"demo.User\"").is_some());
        assert!(s.named("application/x-protobuf").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_or_empty_folder_says_so() {
        let dir = folder("empty", &[("readme.txt", "")]);
        let s = Schemas::load(&[dir.clone(), dir.join("gone")]);
        assert!(s.sources[0].errors[0].contains("no .proto files"));
        assert!(s.sources[1].errors[0].contains("no longer exists"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
