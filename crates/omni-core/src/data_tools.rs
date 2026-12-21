use crate::{OmniError, Result};
use serde_json::Value;
use std::path::Path;

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/* Encodes arbitrary bytes into standard RFC 4648 Base64 without external crates. */
pub fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn file_to_data_uri(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let info = crate::native::analyze_bytes(&bytes)?;
    let b64 = encode_base64(&bytes);
    Ok(format!("data:{};base64,{b64}", info.mime))
}

fn escape_csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/* Converts a JSON array of flat objects into RFC 4180 CSV text. */
pub fn json_to_csv(json_str: &str) -> Result<String> {
    let parsed: Value = serde_json::from_str(json_str)
        .map_err(|e| OmniError::InvalidInput(format!("Invalid JSON: {e}")))?;

    let arr = parsed
        .as_array()
        .ok_or_else(|| OmniError::InvalidInput("JSON root must be an array of objects".into()))?;

    if arr.is_empty() {
        return Ok(String::new());
    }

    let mut headers: Vec<String> = Vec::new();
    for item in arr {
        if let Some(obj) = item.as_object() {
            for key in obj.keys() {
                if !headers.contains(key) {
                    headers.push(key.clone());
                }
            }
        }
    }

    let mut out = headers
        .iter()
        .map(|h| escape_csv_cell(h))
        .collect::<Vec<_>>()
        .join(",");
    out.push('\n');

    for item in arr {
        let obj = item.as_object();
        let row: Vec<String> = headers
            .iter()
            .map(|h| {
                let val = obj
                    .and_then(|o| o.get(h))
                    .map(|v| match v {
                        Value::String(s) => s.clone(),
                        Value::Null => String::new(),
                        other => other.to_string(),
                    })
                    .unwrap_or_default();
                escape_csv_cell(&val)
            })
            .collect();
        out.push_str(&row.join(","));
        out.push('\n');
    }

    Ok(out)
}

/* Converts simple header-row CSV text into pretty-printed JSON. */
pub fn csv_to_json(csv_str: &str) -> Result<String> {
    let mut lines = csv_str.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Ok("[]".to_string());
    };

    let headers: Vec<&str> = header_line.split(',').map(str::trim).collect();
    let mut rows: Vec<Value> = Vec::new();

    for line in lines {
        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        let mut map = serde_json::Map::new();
        for (idx, h) in headers.iter().enumerate() {
            let val = cols.get(idx).copied().unwrap_or("");
            map.insert((*h).to_string(), Value::String(val.to_string()));
        }
        rows.push(Value::Object(map));
    }

    serde_json::to_string_pretty(&rows)
        .map_err(|e| OmniError::InvalidInput(format!("JSON serialization error: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_json_and_csv() {
        let json = r#"[{"name":"Omni","lang":"Rust"},{"name":"Native","lang":"C++20"}]"#;
        let csv = json_to_csv(json).expect("json2csv");
        assert!(csv.contains("lang,name"));
        assert!(csv.contains("Rust,Omni"));

        let back = csv_to_json(&csv).expect("csv2json");
        assert!(back.contains("\"Omni\""));
    }
}
