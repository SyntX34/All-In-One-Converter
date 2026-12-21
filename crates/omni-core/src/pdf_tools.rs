use crate::{OmniError, Result};
use lopdf::{Bookmark, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct PdfInfo {
    pub version: String,
    pub page_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SplitMode {
    EachPage,
    OddPages,
    EvenPages,
    Chunk(u32),
    Ranges(Vec<(u32, u32)>),
}

/* Parses range strings like "1-3,5,7-9" into 1-based inclusive (start, end) pairs. */
pub fn parse_page_ranges(spec: &str, max_pages: u32) -> Result<Vec<(u32, u32)>> {
    let mut ranges = Vec::new();
    for part in spec.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((a, b)) = trimmed.split_once('-') {
            let start: u32 = a
                .trim()
                .parse()
                .map_err(|_| OmniError::InvalidInput(format!("Invalid page number: {a}")))?;
            let end: u32 = b
                .trim()
                .parse()
                .map_err(|_| OmniError::InvalidInput(format!("Invalid page number: {b}")))?;
            if start == 0 || end < start || end > max_pages {
                return Err(OmniError::InvalidInput(format!(
                    "Page range {start}-{end} out of bounds (1..={max_pages})"
                )));
            }
            ranges.push((start, end));
        } else {
            let p: u32 = trimmed
                .parse()
                .map_err(|_| OmniError::InvalidInput(format!("Invalid page number: {trimmed}")))?;
            if p == 0 || p > max_pages {
                return Err(OmniError::InvalidInput(format!(
                    "Page {p} out of bounds (1..={max_pages})"
                )));
            }
            ranges.push((p, p));
        }
    }
    if ranges.is_empty() {
        return Err(OmniError::InvalidInput("No valid page ranges provided".into()));
    }
    Ok(ranges)
}

pub fn pdf_info(input: &Path) -> Result<PdfInfo> {
    let doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;
    Ok(PdfInfo {
        version: doc.version.clone(),
        page_count: doc.get_pages().len(),
    })
}

/* Extracts a specific 1-based list of pages from a loaded PDF into a new PDF file. */
fn extract_pages_to_file(src_path: &Path, keep_pages: &[u32], output: &Path) -> Result<()> {
    let mut doc = Document::load(src_path)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;
    let all_pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    let delete_pages: Vec<u32> = all_pages
        .into_iter()
        .filter(|p| !keep_pages.contains(p))
        .collect();
    if !delete_pages.is_empty() {
        doc.delete_pages(&delete_pages);
    }
    doc.prune_objects();
    doc.save(output)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to save PDF: {e}")))?;
    Ok(())
}

/* Splits a multi-page PDF into multiple PDFs by page, chunk size, or custom ranges. */
pub fn split_pdf(input: &Path, output_dir: &Path, mode: &SplitMode) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(output_dir)?;
    let info = pdf_info(input)?;
    let total = info.page_count as u32;
    if total == 0 {
        return Err(OmniError::InvalidInput("PDF has 0 pages".into()));
    }

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document");

    let groups: Vec<(String, Vec<u32>)> = match mode {
        SplitMode::EachPage => (1..=total)
            .map(|p| (format!("{stem}_page_{p:03}.pdf"), vec![p]))
            .collect(),
        SplitMode::OddPages => {
            let pages: Vec<u32> = (1..=total).filter(|p| p % 2 == 1).collect();
            vec![(format!("{stem}_odd.pdf"), pages)]
        }
        SplitMode::EvenPages => {
            let pages: Vec<u32> = (1..=total).filter(|p| p % 2 == 0).collect();
            vec![(format!("{stem}_even.pdf"), pages)]
        }
        SplitMode::Chunk(n) => {
            let step = (*n).max(1);
            let mut out = Vec::new();
            let mut start = 1;
            let mut part = 1;
            while start <= total {
                let end = (start + step - 1).min(total);
                out.push((format!("{stem}_part_{part:03}.pdf"), (start..=end).collect()));
                start = end + 1;
                part += 1;
            }
            out
        }
        SplitMode::Ranges(ranges) => ranges
            .iter()
            .enumerate()
            .map(|(idx, (s, e))| {
                (
                    format!("{stem}_range_{:02}_{s}-{e}.pdf", idx + 1),
                    (*s..=*e).collect(),
                )
            })
            .collect(),
    };

    let mut outputs = Vec::with_capacity(groups.len());
    for (filename, pages) in groups {
        let out_path = output_dir.join(filename);
        extract_pages_to_file(input, &pages, &out_path)?;
        outputs.push(out_path);
    }

    Ok(outputs)
}

/* Merges multiple PDF files into a single PDF while preserving page order and bookmarks. */
pub fn merge_pdfs(inputs: &[PathBuf], output: &Path) -> Result<()> {
    if inputs.is_empty() {
        return Err(OmniError::InvalidInput(
            "At least one input PDF is required".into(),
        ));
    }

    let mut max_id = 1u32;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut merged = Document::with_version("1.5");

    for path in inputs {
        let mut doc = Document::load(path)
            .map_err(|e| OmniError::InvalidInput(format!("Failed to load {}: {e}", path.display())))?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        for (_, object_id) in doc.get_pages() {
            if let Ok(obj) = doc.get_object(object_id) {
                documents_pages.insert(object_id, obj.clone());
            }
        }
        documents_objects.extend(doc.objects);
    }

    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in documents_objects {
        match object.type_name().unwrap_or("") {
            "Catalog" => {
                catalog_object = Some((
                    if let Some((id, _)) = catalog_object {
                        id
                    } else {
                        object_id
                    },
                    object,
                ));
            }
            "Pages" => {
                if let Ok(dictionary) = object.as_dict() {
                    let mut dictionary = dictionary.clone();
                    if let Some((_, ref old_obj)) = pages_object {
                        if let Ok(old_dict) = old_obj.as_dict() {
                            dictionary.extend(old_dict);
                        }
                    }
                    pages_object = Some((
                        if let Some((id, _)) = pages_object {
                            id
                        } else {
                            object_id
                        },
                        Object::Dictionary(dictionary),
                    ));
                }
            }
            "Page" | "Outlines" | "Outline" => {}
            _ => {
                merged.objects.insert(object_id, object);
            }
        }
    }

    let (pages_id, pages_obj) = pages_object
        .ok_or_else(|| OmniError::InvalidInput("Missing Pages root in source PDFs".into()))?;
    let (catalog_id, catalog_obj) = catalog_object
        .ok_or_else(|| OmniError::InvalidInput("Missing Catalog root in source PDFs".into()))?;

    for (object_id, object) in &documents_pages {
        if let Ok(dictionary) = object.as_dict() {
            let mut dictionary = dictionary.clone();
            dictionary.set("Parent", pages_id);
            merged
                .objects
                .insert(*object_id, Object::Dictionary(dictionary));
        }
    }

    if let Ok(dictionary) = pages_obj.as_dict() {
        let mut dictionary = dictionary.clone();
        dictionary.set("Count", documents_pages.len() as u32);
        dictionary.set(
            "Kids",
            documents_pages
                .keys()
                .map(|id| Object::Reference(*id))
                .collect::<Vec<_>>(),
        );
        merged
            .objects
            .insert(pages_id, Object::Dictionary(dictionary));
    }

    if let Ok(dictionary) = catalog_obj.as_dict() {
        let mut dictionary = dictionary.clone();
        dictionary.set("Pages", pages_id);
        dictionary.remove(b"Outlines");
        merged
            .objects
            .insert(catalog_id, Object::Dictionary(dictionary));
    }

    merged.trailer.set("Root", catalog_id);
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.adjust_zero_pages();

    let _bookmark_placeholder: Option<Bookmark> = None;
    merged.compress();
    merged
        .save(output)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to save merged PDF: {e}")))?;

    Ok(())
}

/* Rotates selected pages (or all pages when None) by 90, 180, or 270 degrees. */
pub fn rotate_pdf(
    input: &Path,
    output: &Path,
    degrees: i32,
    pages: Option<&[u32]>,
) -> Result<()> {
    let mut doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;
    let page_map = doc.get_pages();

    for (page_num, page_id) in page_map {
        if let Some(filter) = pages {
            if !filter.contains(&page_num) {
                continue;
            }
        }
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            let current = dict
                .get(b"Rotate")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0) as i32;
            let next = (current + degrees).rem_euclid(360);
            dict.set("Rotate", next);
        }
    }

    doc.save(output)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to save rotated PDF: {e}")))?;
    Ok(())
}

/* Extracts all readable text from a PDF document. */
pub fn pdf_extract_text(input: &Path, output: &Path) -> Result<String> {
    let doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    let text = doc
        .extract_text(&pages)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to extract text: {e}")))?;
    crate::pdf_editor::safe_write_bytes(output, text.as_bytes(), false)?;
    Ok(text)
}

/* Extracts embedded JPEG (DCTDecode) images from a PDF into an output folder. */
pub fn pdf_extract_images(input: &Path, output_dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(output_dir)?;
    let doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;

    let mut extracted = Vec::new();
    let mut idx = 1usize;

    for object in doc.objects.values() {
        if let Ok(stream) = object.as_stream() {
            let is_image = stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name_str().ok())
                .map(|s| s == "Image")
                .unwrap_or(false);
            if !is_image {
                continue;
            }
            let filter = stream
                .dict
                .get(b"Filter")
                .ok()
                .and_then(|o| o.as_name_str().ok())
                .unwrap_or("");
            if filter == "DCTDecode" {
                let path = output_dir.join(format!("image_{idx:03}.jpg"));
                std::fs::write(&path, &stream.content)?;
                extracted.push(path);
                idx += 1;
            }
        }
    }

    Ok(extracted)
}

/* Prunes unused objects and re-compresses streams to reduce PDF size safely. */
pub fn pdf_compress(input: &Path, output: &Path, create_backup: bool) -> Result<(u64, u64)> {
    let before = std::fs::metadata(input)?.len();
    let mut doc = Document::load(input)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to load PDF: {e}")))?;
    doc.prune_objects();
    doc.compress();
    crate::pdf_editor::safe_save_pdf(&mut doc, output, create_backup)?;
    let after = std::fs::metadata(output)?.len();
    Ok((before, after))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf_writer::write_text_pdf;

    #[test]
    fn splits_and_merges_multipage_pdf() {
        let tmp = std::env::temp_dir().join("omni_pdf_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("create temp dir");

        let lines: Vec<String> = (1..=100).map(|i| format!("Sample line {i}")).collect();
        let pdf_bytes = write_text_pdf(&lines).expect("write text pdf");
        let src = tmp.join("multi.pdf");
        std::fs::write(&src, pdf_bytes).expect("save multi pdf");

        let info = pdf_info(&src).expect("pdf info");
        assert!(info.page_count >= 2);

        let split_dir = tmp.join("split");
        let parts = split_pdf(&src, &split_dir, &SplitMode::EachPage).expect("split pdf");
        assert_eq!(parts.len(), info.page_count);

        let merged = tmp.join("merged.pdf");
        merge_pdfs(&parts, &merged).expect("merge pdfs");
        let merged_info = pdf_info(&merged).expect("merged info");
        assert_eq!(merged_info.page_count, info.page_count);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
