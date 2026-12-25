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
