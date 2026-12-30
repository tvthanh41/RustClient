use mlua::Value;

use crate::shortcut::{ShortcutKey, ShortcutRegistry};

pub(super) fn normalize_resource_key(path: &str) -> String {
    let mut s = path.trim().replace('/', "\\").to_ascii_lowercase();
    while s.contains("\\\\") {
        s = s.replace("\\\\", "\\");
    }
    if !s.starts_with('\\') {
        s.insert(0, '\\');
    }
    s
}

pub(super) fn parse_optional_key(spec: &str) -> Result<Option<ShortcutKey>, ()> {
    if spec.trim().is_empty() {
        return Ok(None);
    }
    ShortcutRegistry::parse_key(spec).map(Some).ok_or(())
}

/// Preserve raw TCVN3/GBK single-byte literals (`0x80..=0xFF`) without UTF-8 conversion failure.
pub(super) fn lua_bytes_to_string(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

pub(super) fn value_to_string(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => Some(lua_bytes_to_string(&s.as_bytes())),
        _ => None,
    }
}

pub(super) fn value_to_expr_string(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => Some(lua_bytes_to_string(&s.as_bytes())),
        Value::Integer(i) => Some(i.to_string()),
        Value::Number(f) => Some(f.to_string()),
        Value::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

pub(super) fn value_to_i32(val: &Value) -> Option<i32> {
    match val {
        Value::Integer(i) => i32::try_from(*i).ok(),
        Value::Number(f) if f.is_finite() => Some(*f as i32),
        _ => None,
    }
}

pub(super) fn value_to_i32_or_parse(val: &Value) -> Option<i32> {
    value_to_i32(val).or_else(|| value_to_string(val).and_then(|s| s.trim().parse::<i32>().ok()))
}

pub(super) fn value_to_u8(val: &Value) -> Option<u8> {
    value_to_i32(val).and_then(|n| u8::try_from(n).ok())
}

pub(super) fn value_to_bool(val: &Value) -> Option<bool> {
    match val {
        Value::Boolean(b) => Some(*b),
        Value::Integer(i) => Some(*i != 0),
        Value::Number(f) if f.is_finite() => Some(*f != 0.0),
        _ => None,
    }
}
