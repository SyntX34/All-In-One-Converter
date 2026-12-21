use crate::{OmniError, Result};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, ObjectId, Stream, StringFormat};
use serde::{Deserialize, Serialize};
use std::path::Path;

/* Writes bytes atomically via a temporary file, optionally backing up an existing target. */
pub fn safe_write_bytes(target: &Path, data: &[u8], create_backup: bool) -> Result<()> {
    if create_backup && target.exists() {
        let mut bak = target.as_os_str().to_os_string();
        bak.push(".bak");
        std::fs::copy(target, bak)?;
    }

    let mut tmp = target.as_os_str().to_os_string();
    tmp.push(".omni.tmp");
    let tmp_path = std::path::PathBuf::from(tmp);

    std::fs::write(&tmp_path, data)?;
    if target.exists() {
        std::fs::remove_file(target)?;
    }
    std::fs::rename(&tmp_path, target)?;
    Ok(())
}

/* Saves a lopdf Document safely using an atomic temp-file swap. */
pub fn safe_save_pdf(doc: &mut Document, target: &Path, create_backup: bool) -> Result<()> {
    let mut buf = Vec::new();
    doc.save_to(&mut buf)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to serialize PDF: {e}")))?;
    safe_write_bytes(target, &buf, create_backup)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PdfMetadataUpdate {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
}

/* Updates PDF /Info metadata fields and saves safely. */
pub fn pdf_set_metadata(
    input: &Path,
    output: &Path,
    meta: &PdfMetadataUpdate,
    create_backup: bool,
) -> Result<()> {
    let mut doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;

    let info_id = if let Ok(Object::Reference(id)) = doc.trailer.get(b"Info") {
        *id
    } else {
        let id = doc.add_object(dictionary! {});
        doc.trailer.set("Info", id);
        id
    };

    if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(info_id) {
        if let Some(ref v) = meta.title {
            dict.set("Title", Object::String(v.as_bytes().to_vec(), StringFormat::Literal));
        }
        if let Some(ref v) = meta.author {
            dict.set("Author", Object::String(v.as_bytes().to_vec(), StringFormat::Literal));
        }
        if let Some(ref v) = meta.subject {
            dict.set("Subject", Object::String(v.as_bytes().to_vec(), StringFormat::Literal));
        }
        if let Some(ref v) = meta.keywords {
            dict.set("Keywords", Object::String(v.as_bytes().to_vec(), StringFormat::Literal));
        }
        dict.set(
            "Producer",
            Object::String(b"OmniConvert by SyntX34".to_vec(), StringFormat::Literal),
        );
    }

    safe_save_pdf(&mut doc, output, create_backup)
}

/* Deletes 1-based page numbers from a PDF and saves safely. */
pub fn pdf_delete_pages(
    input: &Path,
    output: &Path,
    pages_to_delete: &[u32],
    create_backup: bool,
) -> Result<()> {
    if pages_to_delete.is_empty() {
        return Err(OmniError::InvalidInput("No pages specified to delete".into()));
    }
    let mut doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;
    doc.delete_pages(pages_to_delete);
    doc.prune_objects();
    safe_save_pdf(&mut doc, output, create_backup)
}

/* Reorders PDF pages according to a 1-based page order slice (e.g., [3, 1, 2]). */
pub fn pdf_reorder_pages(
    input: &Path,
    output: &Path,
    new_order: &[u32],
    create_backup: bool,
) -> Result<()> {
    let mut doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;
    let page_map = doc.get_pages();

    let mut new_kids: Vec<Object> = Vec::with_capacity(new_order.len());
    for &p in new_order {
        let Some(&obj_id) = page_map.get(&p) else {
            return Err(OmniError::InvalidInput(format!("Page {p} does not exist")));
        };
        new_kids.push(Object::Reference(obj_id));
    }

    let pages_root_id: ObjectId = doc
        .catalog()
        .ok()
        .and_then(|cat| cat.get(b"Pages").ok())
        .and_then(|o| o.as_reference().ok())
        .ok_or_else(|| OmniError::InvalidInput("Missing Pages root in PDF".into()))?;

    if let Ok(Object::Dictionary(pages_dict)) = doc.get_object_mut(pages_root_id) {
        pages_dict.set("Count", new_kids.len() as u32);
        pages_dict.set("Kids", Object::Array(new_kids));
    }

    safe_save_pdf(&mut doc, output, create_backup)
}

/* Overlays a text stamp/watermark onto all or selected pages of a PDF and saves safely. */
pub fn pdf_stamp_text(
    input: &Path,
    output: &Path,
    text: &str,
    x: f32,
    y: f32,
    font_size: f32,
    pages: Option<&[u32]>,
    create_backup: bool,
) -> Result<()> {
    let mut doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
    });

    let page_map = doc.get_pages();
    for (page_num, page_id) in page_map {
        if let Some(filter) = pages {
            if !filter.contains(&page_num) {
                continue;
            }
        }

        /* Ensure the page has a /Resources /Font dictionary with /OmniF1. */
        let resources_id_opt = doc
            .get_object(page_id)
            .ok()
            .and_then(|o| o.as_dict().ok())
            .and_then(|d| d.get(b"Resources").ok())
            .and_then(|r| r.as_reference().ok());

        if let Some(res_id) = resources_id_opt {
            if let Ok(Object::Dictionary(res_dict)) = doc.get_object_mut(res_id) {
                if let Ok(Object::Dictionary(font_dict)) = res_dict.get_mut(b"Font") {
                    font_dict.set("OmniF1", font_id);
                } else {
                    res_dict.set("Font", dictionary! { "OmniF1" => font_id });
                }
            }
        } else if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
            if let Ok(Object::Dictionary(res_dict)) = page_dict.get_mut(b"Resources") {
                if let Ok(Object::Dictionary(font_dict)) = res_dict.get_mut(b"Font") {
                    font_dict.set("OmniF1", font_id);
                } else {
                    res_dict.set("Font", dictionary! { "OmniF1" => font_id });
                }
            } else {
                page_dict.set(
                    "Resources",
                    dictionary! { "Font" => dictionary! { "OmniF1" => font_id } },
                );
            }
        }

        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["OmniF1".into(), font_size.into()]),
                Operation::new("rg", vec![0.85.into(), 0.15.into(), 0.15.into()]),
                Operation::new("Td", vec![x.into(), y.into()]),
                Operation::new("Tj", vec![Object::string_literal(text)]),
                Operation::new("ET", vec![]),
                Operation::new("Q", vec![]),
            ],
        };

        let encoded = content
            .encode()
            .map_err(|e| OmniError::InvalidInput(format!("Failed to encode stamp: {e}")))?;
        let stamp_stream_id = doc.add_object(Stream::new(dictionary! {}, encoded));

        if let Ok(Object::Dictionary(page_dict)) = doc.get_object_mut(page_id) {
            match page_dict.get(b"Contents").ok().cloned() {
                Some(Object::Reference(existing_id)) => {
                    page_dict.set(
                        "Contents",
                        Object::Array(vec![
                            Object::Reference(existing_id),
                            Object::Reference(stamp_stream_id),
                        ]),
                    );
                }
                Some(Object::Array(mut arr)) => {
                    arr.push(Object::Reference(stamp_stream_id));
                    page_dict.set("Contents", Object::Array(arr));
                }
                _ => {
                    page_dict.set("Contents", Object::Reference(stamp_stream_id));
                }
            }
        }
    }

    safe_save_pdf(&mut doc, output, create_backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf_writer::write_text_pdf;

    #[test]
    fn edits_metadata_and_stamps_pdf_safely() {
        let tmp = std::env::temp_dir().join("omni_pdf_editor_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("mkdir");

        let src = tmp.join("doc.pdf");
        let lines = vec!["Hello OmniConvert".to_string()];
        std::fs::write(&src, write_text_pdf(&lines).expect("pdf")).expect("write");

        let meta = PdfMetadataUpdate {
            title: Some("Edited Title".into()),
            author: Some("SyntX34".into()),
            ..Default::default()
        };
        pdf_set_metadata(&src, &src, &meta, true).expect("set metadata");
        assert!(tmp.join("doc.pdf.bak").exists());

        let stamped = tmp.join("stamped.pdf");
        pdf_stamp_text(&src, &stamped, "CONFIDENTIAL", 50.0, 800.0, 18.0, None, false)
            .expect("stamp");
        assert!(stamped.exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
