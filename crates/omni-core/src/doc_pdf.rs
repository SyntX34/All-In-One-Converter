use crate::pdf_writer::write_text_pdf;
use crate::{OmniError, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use zip::ZipArchive;

/* Extracts plain text paragraphs from word/document.xml inside a .docx archive. */
fn extract_docx_paragraphs(input: &Path) -> Result<Vec<String>> {
    let file = File::open(input)?;
    let mut archive = ZipArchive::new(file)?;
    let mut doc_xml = archive.by_name("word/document.xml")?;

    let mut xml_content = String::new();
    doc_xml.read_to_string(&mut xml_content)?;

    let mut reader = Reader::from_str(&xml_content);
    reader.config_mut().trim_text(false);

    let mut paragraphs = Vec::new();
    let mut current_para = String::new();
    let mut in_text = false;

    loop {
        match reader.read_event()? {
            Event::Start(ref e) => match e.name().as_ref() {
                b"w:p" => current_para.clear(),
                b"w:t" => in_text = true,
                _ => {}
            },
            Event::End(ref e) => match e.name().as_ref() {
                b"w:p" => {
                    paragraphs.push(current_para.clone());
                    current_para.clear();
                }
                b"w:t" => in_text = false,
                _ => {}
            },
            Event::Text(e) if in_text => {
                let text = e.unescape().map_err(|err| {
                    OmniError::InvalidInput(format!("XML unescape error: {err}"))
                })?;
                current_para.push_str(&text);
            }
            Event::Eof => break,
            _ => {}
        }
    }

    Ok(paragraphs)
}

pub fn docx_to_pdf(input: &Path, output: &Path, prefer_libreoffice: bool) -> Result<()> {
    if prefer_libreoffice {
        if let (Some(soffice), Some(out_dir)) = (
            crate::settings::resolve_tool_path("soffice"),
            output.parent(),
        ) {
            let status = Command::new(soffice)
                .args([
                    "--headless",
                    "--convert-to",
                    "pdf",
                    "--outdir",
                    &out_dir.to_string_lossy(),
                    &input.to_string_lossy(),
                ])
                .status();

            if let Ok(s) = status {
                if s.success() {
                    if let Some(stem) = input.file_stem() {
                        let generated = out_dir.join(format!("{}.pdf", stem.to_string_lossy()));
                        if generated.exists() && generated != output {
                            std::fs::rename(generated, output)?;
                        }
                        if output.exists() {
                            return Ok(());
                        }
                    }
                }
            }
        }
    }

    let paragraphs = extract_docx_paragraphs(input)?;
    let pdf_bytes = write_text_pdf(&paragraphs)?;
    std::fs::write(output, pdf_bytes)?;
    Ok(())
}

pub fn text_to_pdf(input: &Path, output: &Path) -> Result<()> {
    let content = std::fs::read_to_string(input)?;
    let lines: Vec<String> = content.lines().map(ToOwned::to_owned).collect();
    let pdf_bytes = write_text_pdf(&lines)?;
    std::fs::write(output, pdf_bytes)?;
    Ok(())
}

/* Extracts readable text from a .docx file for live previewing. */
pub fn preview_docx_text(input: &Path) -> Result<String> {
    let paragraphs = extract_docx_paragraphs(input)?;
    Ok(paragraphs.join("\n"))
}

/* Converts a .docx document into a clean Markdown (README.md) file. */
pub fn docx_to_markdown(input: &Path, output: &Path) -> Result<()> {
    let paragraphs = extract_docx_paragraphs(input)?;
    let mut md = String::new();
    for (idx, p) in paragraphs.into_iter().enumerate() {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            continue;
        }
        if idx == 0 && trimmed.len() < 80 {
            md.push_str(&format!("# {trimmed}\n\n"));
        } else {
            md.push_str(&format!("{trimmed}\n\n"));
        }
    }
    crate::pdf_editor::safe_write_bytes(output, md.as_bytes(), false)?;
    Ok(())
}

/* Converts a Markdown / README.md file into a valid .docx Word document. */
pub fn markdown_to_docx(input: &Path, output: &Path) -> Result<()> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    let md = std::fs::read_to_string(input)?;
    let escape_xml = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };

    let mut body_xml = String::new();
    for line in md.lines() {
        let t = line.trim();
        let (text, bold) = if let Some(h) = t.strip_prefix("# ") {
            (h, true)
        } else if let Some(h) = t.strip_prefix("## ") {
            (h, true)
        } else if let Some(h) = t.strip_prefix("### ") {
            (h, true)
        } else {
            (t, false)
        };
        let esc = escape_xml(text);
        if bold {
            body_xml.push_str(&format!(
                "<w:p><w:r><w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">{esc}</w:t></w:r></w:p>"
            ));
        } else {
            body_xml.push_str(&format!(
                "<w:p><w:r><w:t xml:space=\"preserve\">{esc}</w:t></w:r></w:p>"
            ));
        }
    }

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>{body_xml}</w:body>
</w:document>"#
    );

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();
        zip.start_file("[Content_Types].xml", opts)?;
        zip.write_all(content_types.as_bytes())?;
        zip.start_file("_rels/.rels", opts)?;
        zip.write_all(rels.as_bytes())?;
        zip.start_file("word/document.xml", opts)?;
        zip.write_all(doc_xml.as_bytes())?;
        zip.finish()?;
    }

    crate::pdf_editor::safe_write_bytes(output, &buf.into_inner(), false)?;
    Ok(())
}
