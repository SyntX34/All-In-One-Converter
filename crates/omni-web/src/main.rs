use axum::extract::Multipart;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::Router;
use omni_core::doc_pdf::{docx_to_pdf, text_to_pdf};
use omni_core::image_pdf::images_to_pdf_with_layout;
use omni_core::image_tools::{
    image_to_ico, image_to_svg_code, IcoOptions, ResizeQuality, SvgMode, SvgOptions,
};
use omni_core::media::{video_to_audio, AudioFormat, AudioOptions};
use omni_core::native::analyze_bytes;
use omni_core::pdf_tools::{merge_pdfs, parse_page_ranges, pdf_info, split_pdf, SplitMode};
use omni_core::pdf_writer::{ImagePdfLayout, PageSize};
use omni_core::sysinfo_probe::collect_hardware_info;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;

fn unique_temp_path(prefix: &str, ext: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("omni_{prefix}_{nanos}.{ext}"))
}

async fn api_sysinfo() -> impl IntoResponse {
    Json(collect_hardware_info())
}

async fn api_inspect(mut multipart: Multipart) -> Response {
    while let Ok(Some(field)) = multipart.next_field().await {
        if let Ok(bytes) = field.bytes().await {
            return match analyze_bytes(&bytes) {
                Ok(info) => Json(info).into_response(),
                Err(e) => (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
            };
        }
    }
    (StatusCode::BAD_REQUEST, "No file uploaded").into_response()
}

async fn api_img2pdf(mut multipart: Multipart) -> Response {
    let mut temp_inputs = Vec::new();
    let mut page_size = PageSize::Auto;
    let mut landscape = false;
    let mut margin_pt: f32 = 0.0;

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or_default().to_string();
        if name == "page_size" {
            if let Ok(v) = field.text().await {
                page_size = PageSize::from_str_loose(&v);
            }
            continue;
        } else if name == "landscape" {
            if let Ok(v) = field.text().await {
                landscape = v == "true" || v == "1";
            }
            continue;
        } else if name == "margin" {
            if let Ok(v) = field.text().await {
                if let Ok(m) = v.trim().parse::<f32>() {
                    margin_pt = m;
                }
            }
            continue;
        }

        let ext = field
            .file_name()
            .and_then(|n| n.rsplit('.').next())
            .unwrap_or("png")
            .to_string();
        if let Ok(bytes) = field.bytes().await {
            let p = unique_temp_path("img", &ext);
            if std::fs::write(&p, &bytes).is_ok() {
                temp_inputs.push(p);
            }
        }
    }

    if temp_inputs.is_empty() {
        return (StatusCode::BAD_REQUEST, "No images uploaded").into_response();
    }

    let out_pdf = unique_temp_path("out", "pdf");
    let layout = ImagePdfLayout {
        page_size,
        fit_mode: omni_core::pdf_writer::FitMode::Cover,
        landscape,
        margin_pt,
    };
    let res = images_to_pdf_with_layout(&temp_inputs, &out_pdf, layout);
    for p in &temp_inputs {
        let _ = std::fs::remove_file(p);
    }

    match res.and_then(|_| std::fs::read(&out_pdf).map_err(omni_core::OmniError::Io)) {
        Ok(pdf_bytes) => {
            let _ = std::fs::remove_file(&out_pdf);
            (
                [
                    (header::CONTENT_TYPE, "application/pdf"),
                    (
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"converted.pdf\"",
                    ),
                ],
                pdf_bytes,
            )
                .into_response()
        }
        Err(e) => {
            let _ = std::fs::remove_file(&out_pdf);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

async fn api_doc2pdf(mut multipart: Multipart) -> Response {
    let mut uploaded: Option<(PathBuf, String)> = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        let ext = field
            .file_name()
            .and_then(|n| n.rsplit('.').next())
            .unwrap_or("docx")
            .to_ascii_lowercase();
        if let Ok(bytes) = field.bytes().await {
            let p = unique_temp_path("doc", &ext);
            if std::fs::write(&p, &bytes).is_ok() {
                uploaded = Some((p, ext));
                break;
            }
        }
    }

    let Some((in_path, ext)) = uploaded else {
        return (StatusCode::BAD_REQUEST, "No document uploaded").into_response();
    };

    let out_pdf = unique_temp_path("doc_out", "pdf");
    let res = if ext == "docx" {
        docx_to_pdf(&in_path, &out_pdf, true)
    } else {
        text_to_pdf(&in_path, &out_pdf)
    };
    let _ = std::fs::remove_file(&in_path);

    match res.and_then(|_| std::fs::read(&out_pdf).map_err(omni_core::OmniError::Io)) {
        Ok(pdf_bytes) => {
            let _ = std::fs::remove_file(&out_pdf);
            (
                [
                    (header::CONTENT_TYPE, "application/pdf"),
                    (
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"document.pdf\"",
                    ),
                ],
                pdf_bytes,
            )
                .into_response()
        }
        Err(e) => {
            let _ = std::fs::remove_file(&out_pdf);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

async fn api_vid2aud(mut multipart: Multipart) -> Response {
    let mut in_path: Option<PathBuf> = None;
    let mut format_str = "mp3".to_string();
    let mut bitrate = "192k".to_string();
    let mut encoder: Option<String> = None;

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or_default().to_string();
        if name == "format" {
            if let Ok(v) = field.text().await {
                format_str = v;
            }
        } else if name == "bitrate" {
            if let Ok(v) = field.text().await {
                bitrate = v;
            }
        } else if name == "encoder" {
            if let Ok(v) = field.text().await {
                if !v.trim().is_empty() && v != "auto" {
                    encoder = Some(v);
                }
            }
        } else if name == "file" {
            let ext = field
                .file_name()
                .and_then(|n| n.rsplit('.').next())
                .unwrap_or("mp4")
                .to_string();
            if let Ok(bytes) = field.bytes().await {
                let p = unique_temp_path("vid", &ext);
                if std::fs::write(&p, &bytes).is_ok() {
                    in_path = Some(p);
                }
            }
        }
    }

    let Some(video_path) = in_path else {
        return (StatusCode::BAD_REQUEST, "No video uploaded").into_response();
    };

    let fmt = match AudioFormat::from_str_loose(&format_str) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::fs::remove_file(&video_path);
            return (StatusCode::BAD_REQUEST, e.to_string()).into_response();
        }
    };

    let out_audio = unique_temp_path("aud_out", fmt.extension());
    let opts = AudioOptions {
        format: fmt,
        bitrate: Some(bitrate),
        sample_rate: Some(44100),
        channels: Some(2),
        encoder,
    };

    let res = video_to_audio(&video_path, &out_audio, &opts);
    let _ = std::fs::remove_file(&video_path);

    match res.and_then(|p| {
        let data = std::fs::read(&p)?;
        let _ = std::fs::remove_file(&p);
        Ok(data)
    }) {
        Ok(audio_bytes) => {
            let disp = format!("attachment; filename=\"audio.{}\"", fmt.extension());
            (
                [
                    (header::CONTENT_TYPE, "application/octet-stream".to_string()),
                    (header::CONTENT_DISPOSITION, disp),
                ],
                audio_bytes,
            )
                .into_response()
        }
        Err(e) => {
            let _ = std::fs::remove_file(&out_audio);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

async fn api_img2ico(mut multipart: Multipart) -> Response {
    let mut in_path: Option<PathBuf> = None;
    let mut sizes_str = "16,32,48,64,128,256".to_string();
    let mut quality_str = "high".to_string();

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or_default().to_string();
        if name == "sizes" {
            if let Ok(v) = field.text().await {
                sizes_str = v;
            }
        } else if name == "quality" {
            if let Ok(v) = field.text().await {
                quality_str = v;
            }
        } else if name == "file" {
            let ext = field
                .file_name()
                .and_then(|n| n.rsplit('.').next())
                .unwrap_or("png")
                .to_string();
            if let Ok(bytes) = field.bytes().await {
                let p = unique_temp_path("ico_in", &ext);
                if std::fs::write(&p, &bytes).is_ok() {
                    in_path = Some(p);
                }
            }
        }
    }

    let Some(src) = in_path else {
        return (StatusCode::BAD_REQUEST, "No image uploaded").into_response();
    };

    let sizes: Vec<u32> = sizes_str
        .split(',')
        .filter_map(|s| s.trim().parse::<u32>().ok())
        .collect();
    let opts = IcoOptions {
        sizes: if sizes.is_empty() {
            vec![16, 32, 48, 64, 128, 256]
        } else {
            sizes
        },
        quality: ResizeQuality::from_str_loose(&quality_str),
    };

    let out_ico = unique_temp_path("ico_out", "ico");
    let res = image_to_ico(&src, &out_ico, &opts);
    let _ = std::fs::remove_file(&src);

    match res.and_then(|_| std::fs::read(&out_ico).map_err(omni_core::OmniError::Io)) {
        Ok(ico_bytes) => {
            let _ = std::fs::remove_file(&out_ico);
            (
                [
                    (header::CONTENT_TYPE, "image/x-icon"),
                    (
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"icon.ico\"",
                    ),
                ],
                ico_bytes,
            )
                .into_response()
        }
        Err(e) => {
            let _ = std::fs::remove_file(&out_ico);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

async fn api_img2svg(mut multipart: Multipart) -> Response {
    let mut in_path: Option<PathBuf> = None;
    let mut mode_str = "vector".to_string();
    let mut max_width: u32 = 96;

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or_default().to_string();
        if name == "mode" {
            if let Ok(v) = field.text().await {
                mode_str = v;
            }
        } else if name == "max_width" {
            if let Ok(v) = field.text().await {
                if let Ok(w) = v.trim().parse::<u32>() {
                    max_width = w;
                }
            }
        } else if name == "file" {
            let ext = field
                .file_name()
                .and_then(|n| n.rsplit('.').next())
                .unwrap_or("png")
                .to_string();
            if let Ok(bytes) = field.bytes().await {
                let p = unique_temp_path("svg_in", &ext);
                if std::fs::write(&p, &bytes).is_ok() {
                    in_path = Some(p);
                }
            }
        }
    }

    let Some(src) = in_path else {
        return (StatusCode::BAD_REQUEST, "No image uploaded").into_response();
    };

    let opts = SvgOptions {
        mode: if mode_str.eq_ignore_ascii_case("embed") {
            SvgMode::Embed
        } else {
            SvgMode::Vector
        },
        max_width,
        color_step: 16,
    };

    let res = image_to_svg_code(&src, &opts);
    let _ = std::fs::remove_file(&src);

    match res {
        Ok(svg) => ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn api_pdf_merge(mut multipart: Multipart) -> Response {
    let mut temp_inputs = Vec::new();
    while let Ok(Some(field)) = multipart.next_field().await {
        if let Ok(bytes) = field.bytes().await {
            let p = unique_temp_path("merge_in", "pdf");
            if std::fs::write(&p, &bytes).is_ok() {
                temp_inputs.push(p);
            }
        }
    }

    if temp_inputs.is_empty() {
        return (StatusCode::BAD_REQUEST, "No PDF files uploaded").into_response();
    }

    let out_pdf = unique_temp_path("merged", "pdf");
    let res = merge_pdfs(&temp_inputs, &out_pdf);
    for p in &temp_inputs {
        let _ = std::fs::remove_file(p);
    }

    match res.and_then(|_| std::fs::read(&out_pdf).map_err(omni_core::OmniError::Io)) {
        Ok(pdf_bytes) => {
            let _ = std::fs::remove_file(&out_pdf);
            (
                [
                    (header::CONTENT_TYPE, "application/pdf"),
                    (
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"merged.pdf\"",
                    ),
                ],
                pdf_bytes,
            )
                .into_response()
        }
        Err(e) => {
            let _ = std::fs::remove_file(&out_pdf);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

async fn api_pdf_split(mut multipart: Multipart) -> Response {
    let mut in_path: Option<PathBuf> = None;
    let mut mode_str = "each".to_string();
    let mut ranges_str = String::new();
    let mut chunk_size: u32 = 1;

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or_default().to_string();
        if name == "mode" {
            if let Ok(v) = field.text().await {
                mode_str = v;
            }
        } else if name == "ranges" {
            if let Ok(v) = field.text().await {
                ranges_str = v;
            }
        } else if name == "chunk" {
            if let Ok(v) = field.text().await {
                if let Ok(c) = v.trim().parse::<u32>() {
                    chunk_size = c.max(1);
                }
            }
        } else if name == "file" {
            if let Ok(bytes) = field.bytes().await {
                let p = unique_temp_path("split_in", "pdf");
                if std::fs::write(&p, &bytes).is_ok() {
                    in_path = Some(p);
                }
            }
        }
    }

    let Some(src) = in_path else {
        return (StatusCode::BAD_REQUEST, "No PDF uploaded").into_response();
    };

    let split_dir = unique_temp_path("split_dir", "d");
    let res = pdf_info(&src).and_then(|info| {
        let mode = if mode_str == "ranges" && !ranges_str.trim().is_empty() {
            SplitMode::Ranges(parse_page_ranges(&ranges_str, info.page_count as u32)?)
        } else if mode_str == "chunk" {
            SplitMode::Chunk(chunk_size)
        } else {
            SplitMode::EachPage
        };
        split_pdf(&src, &split_dir, &mode)
    });
    let _ = std::fs::remove_file(&src);

    match res {
        Ok(files) => {
            /* Return JSON list of created file count and first PDF or ZIP summary. */
            let names: Vec<String> = files
                .iter()
                .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(ToOwned::to_owned))
                .collect();
            let _ = std::fs::remove_dir_all(&split_dir);
            Json(serde_json::json!({
                "split_count": names.len(),
                "files": names
            }))
            .into_response()
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&split_dir);
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
        }
    }
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/api/sysinfo", get(api_sysinfo))
        .route("/api/inspect", post(api_inspect))
        .route("/api/img2pdf", post(api_img2pdf))
        .route("/api/img2ico", post(api_img2ico))
        .route("/api/img2svg", post(api_img2svg))
        .route("/api/doc2pdf", post(api_doc2pdf))
        .route("/api/pdf-merge", post(api_pdf_merge))
        .route("/api/pdf-split", post(api_pdf_split))
        .route("/api/vid2aud", post(api_vid2aud))
        .fallback_service(ServeDir::new("web"))
        .layer(CorsLayer::permissive());

    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    println!("OmniConvert Web UI running at http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind port 8080");
    axum::serve(listener, app).await.expect("Server error");
}
