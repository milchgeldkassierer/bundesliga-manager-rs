//! Shared with BMP2026Eddi. Container revision and dataset semantics are independent.
use serde_json::{Value, json};
pub const FORMAT: &str = "1.0";
pub const BASE: &str = "2.0.0";
fn parts<const N: usize>(s: &str) -> Option<[u32; N]> {
    let mut out = [0; N];
    let mut it = s.split('.');
    for v in &mut out {
        let part = it.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        *v = part.parse().ok()?;
    }
    it.next().is_none().then_some(out)
}
pub fn stamp(m: &mut Value) {
    for (k, v) in [("dataFormatVersion", FORMAT), ("minBmpVersion", BASE)] {
        if m.get(k).is_none() {
            m[k] = json!(v)
        }
    }
}
pub fn check(m: &Value) -> Result<(), String> {
    let get = |key: &str, default: &str| -> Result<String, String> {
        match m.get(key) {
            None => Ok(default.into()),
            Some(v) => v
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{key}: expected string")),
        }
    };
    let format = get("dataFormatVersion", FORMAT)?;
    let min = get("minBmpVersion", BASE)?;
    let f = parts::<2>(&format).ok_or("dataFormatVersion: expected major.minor")?;
    let v = parts::<3>(&min).ok_or("minBmpVersion: expected major.minor.patch")?;
    let current = env!("CARGO_PKG_VERSION");
    if v > parts::<3>(current).ok_or("invalid application version")? {
        return Err(format!(
            "minBmpVersion: BMP2026 >= {min} required ({current})"
        ));
    }
    let max = parts::<2>(FORMAT).unwrap();
    if f[0] != max[0] || f > max {
        return Err(format!(
            "dataFormatVersion: {format} unsupported (max {FORMAT})"
        ));
    }
    Ok(())
}
/// Only decompress the bounded manifest before interpreting any payload.
pub fn header<R: std::io::Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
) -> Result<Value, String> {
    use std::io::Read;
    let file = zip
        .by_name("manifest.json")
        .map_err(|e| format!("manifest.json: {e}"))?;
    let mut bytes = Vec::new();
    file.take(65537)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("manifest.json > 65536".into());
    }
    let m: Value = serde_json::from_slice(&bytes).map_err(|e| format!("manifest.json: {e}"))?;
    if m["format"] != "bmp-data" || !matches!(m["version"].as_u64(), Some(1 | 2)) {
        return Err("bmp-data: unsupported container".into());
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        let mut m = json!({"version":1});
        check(&m).unwrap();
        stamp(&mut m);
        assert_eq!(m["version"], 1);
        check(&m).unwrap();
        for v in [
            json!("1.1"),
            json!("2.0"),
            json!(1.0),
            json!("01.0"),
            Value::Null,
        ] {
            assert!(check(&json!({"dataFormatVersion":v})).is_err())
        }
        for v in ["20.0.0", "2.0.999999", "2.1", "1.2.3.4", "2.+0.0", ""] {
            assert!(check(&json!({"minBmpVersion":v})).is_err())
        }
        assert!(check(&json!({"minBmpVersion":"1.10.0"})).is_ok());
        assert!(parts::<3>("2.10.0") > parts::<3>("2.9.9"));
    }
}
