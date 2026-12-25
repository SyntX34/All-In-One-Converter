pub mod archive_tools;
pub mod data_tools;
pub mod doc_editor;
pub mod doc_pdf;
pub mod image_pdf;
pub mod image_tools;
pub mod media;
pub mod metadata;
pub mod native;
pub mod ocr;
pub mod pdf_editor;
pub mod pdf_tools;
pub mod pdf_writer;
pub mod settings;
pub mod sysinfo_probe;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum OmniError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),

    #[error("ZIP archive error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("XML parsing error: {0}")]
    Xml(#[from] quick_xml::Error),

    #[error("Native analyzer error: {0}")]
    Native(String),

    #[error("Unsupported format or invalid input: {0}")]
    InvalidInput(String),

    #[error("External tool error: {0}")]
    ExternalTool(String),
}

pub type Result<T> = std::result::Result<T, OmniError>;
