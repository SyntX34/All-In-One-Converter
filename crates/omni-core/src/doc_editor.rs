use crate::pdf_editor::safe_write_bytes;
use crate::Result;
use std::fs::File;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/* Performs format-preserving find-and-replace inside a .docx file and saves atomically. */
pub fn docx_find_replace(
    input: &Path,
    output: &Path,
    find: &str,
    replace: &str,
    create_backup: bool,
) -> Result<usize> {
    let file = File::open(input)?;
    let mut archive = ZipArchive::new(file)?;

    let mut out_buf = Cursor::new(Vec::new());
    let mut replacements = 0usize;

    {
        let mut writer = ZipWriter::new(&mut out_buf);
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry.name().to_string();
            let options = SimpleFileOptions::default().compression_method(entry.compression());

            if entry.is_dir() {
                writer.add_directory(name, options)?;
                continue;
            }

            let mut data = Vec::new();
            entry.read_to_end(&mut data)?;

            if name == "word/document.xml" {
                if let Ok(xml) = String::from_utf8(data.clone()) {
                    if !find.is_empty() {
                        replacements = xml.matches(find).count();
                        let updated = xml.replace(find, replace);
                        data = updated.into_bytes();
                    }
                }
            }

            writer.start_file(name, options)?;
            writer.write_all(&data)?;
        }
        writer.finish()?;
    }

    safe_write_bytes(output, &out_buf.into_inner(), create_backup)?;
    Ok(replacements)
}
