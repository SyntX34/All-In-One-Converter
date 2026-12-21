use crate::{OmniError, Result};
use serde_json::Value;
use std::path::Path;

/* Encodes arbitrary bytes into Base64 using the C++20 native engine. */
pub fn encode_base64(input: &[u8]) -> String {
    crate::native::base64_encode_native(input).unwrap_or_default()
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

/* Formats or minifies a JSON string. */
pub fn json_format(json_str: &str, minify: bool) -> Result<String> {
    let val: Value = serde_json::from_str(json_str)
        .map_err(|e| OmniError::InvalidInput(format!("Invalid JSON: {e}")))?;
    if minify {
        serde_json::to_string(&val)
    } else {
        serde_json::to_string_pretty(&val)
    }
    .map_err(|e| OmniError::InvalidInput(format!("JSON format error: {e}")))
}

/* Converts Markdown text into a clean standalone styled HTML document. */
pub fn markdown_to_html(md: &str, title: &str) -> String {
    let mut body = String::new();
    for line in md.lines() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("### ") {
            body.push_str(&format!("<h3>{h}</h3>\n"));
        } else if let Some(h) = t.strip_prefix("## ") {
            body.push_str(&format!("<h2>{h}</h2>\n"));
        } else if let Some(h) = t.strip_prefix("# ") {
            body.push_str(&format!("<h1>{h}</h1>\n"));
        } else if let Some(li) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            body.push_str(&format!("<li>{li}</li>\n"));
        } else if t.is_empty() {
            body.push_str("<br/>\n");
        } else {
            body.push_str(&format!("<p>{t}</p>\n"));
        }
    }

    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"UTF-8\"/>\n\
         <title>{title}</title>\n\
         <style>body{{font-family:system-ui,sans-serif;max-width:820px;margin:2rem auto;padding:0 1rem;line-height:1.6;color:#1f2328;}}h1,h2,h3{{margin-top:1.5rem;}}</style>\n\
         </head>\n<body>\n{body}</body>\n</html>\n"
    )
}

/* Generates a scannable SVG QR code for any text or URL. */
pub fn generate_qr_svg(content: &str) -> Result<String> {
    let code = qrcode::QrCode::new(content.as_bytes())
        .map_err(|e| OmniError::InvalidInput(format!("QR generation failed: {e}")))?;
    let svg = code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(256, 256)
        .dark_color(qrcode::render::svg::Color("#111111"))
        .light_color(qrcode::render::svg::Color("#ffffff"))
        .build();
    Ok(svg)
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
