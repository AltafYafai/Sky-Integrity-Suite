// SPDX-License-Identifier: GPL-3.0-only
// Modified 2026-10-24: independent stop gate, readable without valid fingerprint configuration.
use crate::{Engine, files};
pub fn gated(engine: &Engine) -> bool {
    if !engine.data.join("disabled").exists() {
        return false;
    }
    let stopped = files::read(&engine.data.join("disabled"));
    let acknowledged = files::read(&engine.data.join("enabled-token"));
    match (stopped, acknowledged) {
        (Ok(a), Ok(b)) => {
            !engine.data.join("enabled-token").exists()
                || a.is_empty()
                || a.len() > 128
                || b.len() > 128
                || a != b
        }
        _ => true,
    }
}
pub fn disabled(engine: &Engine) -> bool {
    if gated(engine) {
        return true;
    }
    // Enabled by default: only an explicit `false` (or a malformed
    // value/file) disables the engine. The emergency-stop gate above
    // still wins, so a deliberate stop is never overridden.
    match files::json_file(&engine.data.join("options.json")) {
        Ok(value) if value.is_object() => match value.get("enabled") {
            None => false,
            Some(serde_json::Value::Bool(enabled)) => !enabled,
            Some(_) => true,
        },
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enabled_by_default_unless_explicitly_disabled() {
        let root = tempfile::tempdir().unwrap();
        let engine = Engine {
            data: root.path().into(),
            module: root.path().into(),
            sysroot: root.path().into(),
        };
        // No options file at all: enabled by default.
        assert!(!disabled(&engine));
        for options in [
            "",
            "{}",
            r#"{"mode":"scripts-only"}"#,
            r#"{"enabled":true}"#,
        ] {
            files::atomic(&engine.data.join("options.json"), options.as_bytes()).unwrap();
            assert!(!disabled(&engine), "{options}");
        }
        for options in [
            r#"{"enabled":false}"#,
            r#"{"enabled":null}"#,
            r#"{"enabled":"true"}"#,
            r#"{"enabled":1}"#,
            "{broken",
            "[]",
        ] {
            files::atomic(&engine.data.join("options.json"), options.as_bytes()).unwrap();
            assert!(disabled(&engine), "{options}");
        }
    }
    #[test]
    fn empty_tokens_cannot_acknowledge_shutdown() {
        let root = tempfile::tempdir().unwrap();
        let engine = Engine {
            data: root.path().into(),
            module: root.path().into(),
            sysroot: root.path().into(),
        };
        files::atomic(&engine.data.join("disabled"), b"").unwrap();
        files::atomic(&engine.data.join("enabled-token"), b"").unwrap();
        assert!(gated(&engine));
        files::atomic(&engine.data.join("disabled"), b"valid-stop").unwrap();
        files::atomic(&engine.data.join("enabled-token"), b"valid-stop").unwrap();
        assert!(!gated(&engine));
        files::atomic(&engine.data.join("enabled-token"), b"").unwrap();
        assert!(gated(&engine));
    }
}
