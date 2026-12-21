use crate::native::{crc32_native, sha256_hex_native};
use crate::{OmniError, Result};
use serde::Serialize;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize)]
pub struct FileChecksums {
    pub path: String,
    pub size_bytes: u64,
    pub crc32_hex: String,
    pub sha256_hex: String,
}

/* Computes CRC32 and SHA-256 checksums for a file using the C++20 native hasher. */
pub fn compute_file_checksums(path: &Path) -> Result<FileChecksums> {
    let bytes = std::fs::read(path)?;
    let crc = crc32_native(&bytes);
    let sha256 = sha256_hex_native(&bytes)?;
    Ok(FileChecksums {
        path: path.display().to_string(),
        size_bytes: bytes.len() as u64,
        crc32_hex: format!("{crc:08x}"),
        sha256_hex: sha256,
    })
}

/* Packs multiple files into a single DEFLATE-compressed ZIP archive. */
pub fn zip_create(inputs: &[PathBuf], output: &Path) -> Result<()> {
    if inputs.is_empty() {
        return Err(OmniError::InvalidInput("No input files provided".into()));
    }
    let file = File::create(output)?;
    let mut writer = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for path in inputs {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file.bin");
        let data = std::fs::read(path)?;
        writer.start_file(name, opts)?;
        writer.write_all(&data)?;
    }

    writer.finish()?;
    Ok(())
}

/* Extracts all entries from a ZIP archive into an output directory safely. */
pub fn zip_extract(input: &Path, out_dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(out_dir)?;
    let file = File::open(input)?;
    let mut archive = ZipArchive::new(file)?;
    let mut extracted = Vec::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(rel) = entry.enclosed_name().map(PathBuf::from) else {
            continue;
        };
        let target = out_dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            std::fs::write(&target, buf)?;
            extracted.push(target);
        }
    }

    Ok(extracted)
}

/* Bulk-renames files in a directory with prefix, sequential index, and suffix. */
pub fn batch_rename(
    dir: &Path,
    prefix: &str,
    suffix: &str,
    start_index: usize,
    dry_run: bool,
) -> Result<Vec<(PathBuf, PathBuf)>> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.is_file())
        .collect();
    entries.sort();

    let mut plan = Vec::with_capacity(entries.len());
    for (i, src) in entries.into_iter().enumerate() {
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        let num = start_index + i;
        let new_name = format!("{prefix}{num:03}{suffix}{ext}");
        let dst = dir.join(new_name);
        if !dry_run && src != dst {
            std::fs::rename(&src, &dst)?;
        }
        plan.push((src, dst));
    }

    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_zips_roundtrip() {
        let tmp = std::env::temp_dir().join("omni_archive_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("mkdir");

        let sample = tmp.join("hello.txt");
        std::fs::write(&sample, b"abc").expect("write");

        let sums = compute_file_checksums(&sample).expect("checksums");
        /* Standard FIPS 180-4 SHA-256 test vector for "abc" */
        assert_eq!(
            sums.sha256_hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(sums.crc32_hex, "352441c2");

        let zip_path = tmp.join("pack.zip");
        zip_create(&[sample.clone()], &zip_path).expect("zip");
        let out_dir = tmp.join("unzipped");
        let files = zip_extract(&zip_path, &out_dir).expect("unzip");
        assert_eq!(files.len(), 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
