#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use omni_core::archive_tools::{compute_file_checksums, zip_create, zip_extract};
use omni_core::data_tools::generate_qr_svg;
use omni_core::doc_editor::docx_find_replace;
use omni_core::doc_pdf::{docx_to_pdf, text_to_pdf};
use omni_core::image_pdf::images_to_pdf_with_layout;
use omni_core::image_tools::{
    image_to_ico, image_to_svg_code, IcoOptions, ResizeQuality, SvgMode, SvgOptions,
};
use omni_core::media::{video_to_audio, AudioFormat, AudioOptions};
use omni_core::native::analyze_file;
use omni_core::pdf_editor::{
    pdf_delete_pages, pdf_set_metadata, pdf_stamp_text, PdfMetadataUpdate,
};
use omni_core::pdf_tools::{merge_pdfs, parse_page_ranges, pdf_info, split_pdf, SplitMode};
use omni_core::pdf_writer::{ImagePdfLayout, PageSize};
use omni_core::settings::{apply_autostart, load_settings, save_settings, AppSettings, AppTheme};
use omni_core::sysinfo_probe::{collect_hardware_info, HardwareInfo};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    ImagesToPdf,
    PdfTools,
    Editor,
    ImageTools,
    Documents,
    VideoToAudio,
    Utilities,
    Inspector,
    Hardware,
    Settings,
}

struct OmniGuiApp {
    tab: Tab,
    settings: AppSettings,
    hw: HardwareInfo,
    status: String,

    /* Images -> PDF */
    img_inputs: Vec<PathBuf>,
    pdf_page_size: String,
    pdf_landscape: bool,
    pdf_margin: f32,

    /* PDF Tools */
    pdf_merge_inputs: Vec<PathBuf>,
    pdf_split_input: Option<PathBuf>,
    pdf_split_mode: String,
    pdf_split_spec: String,

    /* Image Tools (ICO & SVG) */
    ico_input: Option<PathBuf>,
    ico_sizes: String,
    ico_quality: String,
    svg_input: Option<PathBuf>,
    svg_mode: String,
    svg_max_width: u32,
    svg_preview: String,

    /* Documents */
    doc_input: Option<PathBuf>,
    doc_use_libreoffice: bool,

    /* Video -> Audio */
    vid_input: Option<PathBuf>,
    aud_format: String,
    aud_bitrate: String,
    aud_encoder: String,

    /* C++20 Inspector */
    inspect_output: String,

    /* Utilities (Checksum, QR, ZIP) */
    checksum_output: String,
    qr_text: String,

    /* PDF & DOCX Safe Editor */
    edit_pdf_path: Option<PathBuf>,
    edit_pdf_title: String,
    edit_pdf_author: String,
    edit_pdf_stamp: String,
    edit_pdf_delete_pages: String,
    edit_docx_path: Option<PathBuf>,
    edit_docx_find: String,
    edit_docx_replace: String,
    edit_create_backup: bool,
}

impl OmniGuiApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = load_settings();
        apply_theme(&cc.egui_ctx, settings.theme);

        let pdf_page_size = settings.default_pdf_page_size.clone();
        let aud_format = settings.default_audio_format.clone();
        let aud_bitrate = settings.default_audio_bitrate.clone();

        Self {
            tab: Tab::ImagesToPdf,
            settings,
            hw: collect_hardware_info(),
            status: "Ready — OmniConvert by SyntX34".to_string(),
            img_inputs: Vec::new(),
            pdf_page_size,
            pdf_landscape: false,
            pdf_margin: 0.0,
            pdf_merge_inputs: Vec::new(),
            pdf_split_input: None,
            pdf_split_mode: "each".to_string(),
            pdf_split_spec: "1-2,3-4".to_string(),
            ico_input: None,
            ico_sizes: "16,32,48,64,128,256".to_string(),
            ico_quality: "high".to_string(),
            svg_input: None,
            svg_mode: "vector".to_string(),
            svg_max_width: 96,
            svg_preview: String::new(),
            doc_input: None,
            doc_use_libreoffice: true,
            vid_input: None,
            aud_format,
            aud_bitrate,
            aud_encoder: "auto".to_string(),
            inspect_output: String::new(),
            checksum_output: String::new(),
            qr_text: "https://github.com/SyntX34/All-In-One-Converter".to_string(),
            edit_pdf_path: None,
            edit_pdf_title: String::new(),
            edit_pdf_author: "SyntX34".to_string(),
            edit_pdf_stamp: "CONFIDENTIAL".to_string(),
            edit_pdf_delete_pages: String::new(),
            edit_docx_path: None,
            edit_docx_find: String::new(),
            edit_docx_replace: String::new(),
            edit_create_backup: true,
        }
    }
}

fn apply_theme(ctx: &egui::Context, theme: AppTheme) {
    match theme {
        AppTheme::Light => ctx.set_visuals(egui::Visuals::light()),
        AppTheme::Dark => ctx.set_visuals(egui::Visuals::dark()),
        AppTheme::Midnight => {
            let mut v = egui::Visuals::dark();
            v.panel_fill = egui::Color32::from_rgb(12, 15, 24);
            v.window_fill = egui::Color32::from_rgb(16, 20, 32);
            v.selection.bg_fill = egui::Color32::from_rgb(56, 130, 246);
            ctx.set_visuals(v);
        }
    }
}

impl eframe::App for OmniGuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("nav_panel")
            .resizable(false)
            .min_width(180.0)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.heading("OmniConvert");
                ui.small("by SyntX34 • C++20 + Rust");
                ui.separator();

                let nav = [
                    (Tab::ImagesToPdf, "Images -> 1 PDF"),
                    (Tab::PdfTools, "PDF Split & Merge"),
                    (Tab::Editor, "PDF & Doc Editor"),
                    (Tab::ImageTools, "ICO & SVG Tools"),
                    (Tab::Documents, "DOCX / TXT -> PDF"),
                    (Tab::VideoToAudio, "Video -> Audio"),
                    (Tab::Utilities, "ZIP, Hash & QR"),
                    (Tab::Inspector, "C++20 Inspector"),
                    (Tab::Hardware, "Hardware Info"),
                    (Tab::Settings, "Settings"),
                ];

                for (t, label) in nav {
                    if ui.selectable_label(self.tab == t, label).clicked() {
                        self.tab = t;
                    }
                }
            });

        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small("Apache-2.0 • Copyright SyntX34");
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::ImagesToPdf => self.ui_images_to_pdf(ui),
                Tab::PdfTools => self.ui_pdf_tools(ui),
                Tab::Editor => self.ui_editor(ui),
                Tab::ImageTools => self.ui_image_tools(ui),
                Tab::Documents => self.ui_documents(ui),
                Tab::VideoToAudio => self.ui_video_to_audio(ui),
                Tab::Utilities => self.ui_utilities(ui),
                Tab::Inspector => self.ui_inspector(ui),
                Tab::Hardware => self.ui_hardware(ui),
                Tab::Settings => self.ui_settings(ctx, ui),
            });
        });
    }
}

impl OmniGuiApp {
    fn ui_images_to_pdf(&mut self, ui: &mut egui::Ui) {
        ui.heading("Multiple Images -> 1 PDF");
        ui.label("Combine JPEG, PNG, WebP, BMP, or TIFF images into one configurable PDF.");
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            if ui.button("Add Images...").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Images", &["jpg", "jpeg", "png", "webp", "bmp", "tiff"])
                    .pick_files()
                {
                    self.img_inputs.extend(files);
                }
            }
            if ui.button("Clear List").clicked() {
                self.img_inputs.clear();
            }
        });

        ui.label(format!("Selected images: {}", self.img_inputs.len()));
        for p in &self.img_inputs {
            ui.small(p.display().to_string());
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Page Size:");
            egui::ComboBox::from_id_salt("pdf_ps")
                .selected_text(&self.pdf_page_size)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.pdf_page_size, "auto".into(), "auto");
                    ui.selectable_value(&mut self.pdf_page_size, "a4".into(), "a4");
                    ui.selectable_value(&mut self.pdf_page_size, "letter".into(), "letter");
                });
            ui.checkbox(&mut self.pdf_landscape, "Landscape");
            ui.label("Margin (pt):");
            ui.add(egui::DragValue::new(&mut self.pdf_margin).range(0.0..=144.0));
        });

        ui.add_space(8.0);
        if ui.button("Convert to PDF...").clicked() {
            if self.img_inputs.is_empty() {
                self.status = "Select at least one image first.".into();
                return;
            }
            if let Some(out) = rfd::FileDialog::new()
                .set_file_name("converted.pdf")
                .add_filter("PDF", &["pdf"])
                .save_file()
            {
                let layout = ImagePdfLayout {
                    page_size: PageSize::from_str_loose(&self.pdf_page_size),
                    landscape: self.pdf_landscape,
                    margin_pt: self.pdf_margin,
                };
                match images_to_pdf_with_layout(&self.img_inputs, &out, layout) {
                    Ok(_) => self.status = format!("Saved PDF to {}", out.display()),
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
        }
    }

    fn ui_pdf_tools(&mut self, ui: &mut egui::Ui) {
        ui.heading("PDF Split & Merge");
        ui.add_space(6.0);

        ui.group(|ui| {
            ui.label("Split 1 Multi-Page PDF -> Multiple PDFs");
            if ui.button("Select Source PDF...").clicked() {
                self.pdf_split_input = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf"])
                    .pick_file();
            }
            if let Some(ref p) = self.pdf_split_input {
                ui.small(format!("Source: {}", p.display()));
            }
            ui.horizontal(|ui| {
                ui.label("Mode:");
                egui::ComboBox::from_id_salt("split_mode")
                    .selected_text(&self.pdf_split_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.pdf_split_mode, "each".into(), "each");
                        ui.selectable_value(&mut self.pdf_split_mode, "chunk".into(), "chunk");
                        ui.selectable_value(&mut self.pdf_split_mode, "ranges".into(), "ranges");
                    });
                if self.pdf_split_mode != "each" {
                    ui.label("Spec:");
                    ui.text_edit_singleline(&mut self.pdf_split_spec);
                }
            });
            if ui.button("Split PDF into Folder...").clicked() {
                if let (Some(src), Some(dir)) = (
                    self.pdf_split_input.clone(),
                    rfd::FileDialog::new().pick_folder(),
                ) {
                    let res = pdf_info(&src).and_then(|info| {
                        let mode = match self.pdf_split_mode.as_str() {
                            "chunk" => SplitMode::Chunk(self.pdf_split_spec.trim().parse().unwrap_or(2)),
                            "ranges" => SplitMode::Ranges(parse_page_ranges(
                                &self.pdf_split_spec,
                                info.page_count as u32,
                            )?),
                            _ => SplitMode::EachPage,
                        };
                        split_pdf(&src, &dir, &mode)
                    });
                    match res {
                        Ok(files) => {
                            self.status = format!("Created {} PDFs in {}", files.len(), dir.display());
                        }
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label("Merge Multiple PDFs -> 1 PDF");
            ui.horizontal(|ui| {
                if ui.button("Add PDFs...").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .pick_files()
                    {
                        self.pdf_merge_inputs.extend(files);
                    }
                }
                if ui.button("Clear").clicked() {
                    self.pdf_merge_inputs.clear();
                }
            });
            ui.label(format!("Queued PDFs: {}", self.pdf_merge_inputs.len()));
            if ui.button("Merge PDFs...").clicked() && !self.pdf_merge_inputs.is_empty() {
                if let Some(out) = rfd::FileDialog::new()
                    .set_file_name("merged.pdf")
                    .add_filter("PDF", &["pdf"])
                    .save_file()
                {
                    match merge_pdfs(&self.pdf_merge_inputs, &out) {
                        Ok(_) => self.status = format!("Merged PDF saved to {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });
    }

    fn ui_editor(&mut self, ui: &mut egui::Ui) {
        ui.heading("PDF & Document Editor (Safe Atomic Save)");
        ui.checkbox(
            &mut self.edit_create_backup,
            "Create .bak backup automatically when overwriting",
        );
        ui.add_space(6.0);

        ui.group(|ui| {
            ui.label("PDF Editor — Metadata, Watermark Stamp & Delete Pages");
            if ui.button("Open PDF...").clicked() {
                self.edit_pdf_path = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf"])
                    .pick_file();
            }
            if let Some(ref p) = self.edit_pdf_path {
                ui.small(format!("Loaded: {}", p.display()));
            }
            ui.horizontal(|ui| {
                ui.label("Title:");
                ui.text_edit_singleline(&mut self.edit_pdf_title);
                ui.label("Author:");
                ui.text_edit_singleline(&mut self.edit_pdf_author);
            });
            if ui.button("Save PDF Metadata...").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_pdf_path.clone(),
                    rfd::FileDialog::new()
                        .set_file_name("edited.pdf")
                        .add_filter("PDF", &["pdf"])
                        .save_file(),
                ) {
                    let meta = PdfMetadataUpdate {
                        title: (!self.edit_pdf_title.is_empty()).then(|| self.edit_pdf_title.clone()),
                        author: (!self.edit_pdf_author.is_empty()).then(|| self.edit_pdf_author.clone()),
                        ..Default::default()
                    };
                    match pdf_set_metadata(&src, &out, &meta, self.edit_create_backup) {
                        Ok(_) => self.status = format!("Safely saved metadata to {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Watermark / Stamp Text:");
                ui.text_edit_singleline(&mut self.edit_pdf_stamp);
            });
            if ui.button("Apply Stamp & Safe Save...").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_pdf_path.clone(),
                    rfd::FileDialog::new()
                        .set_file_name("stamped.pdf")
                        .add_filter("PDF", &["pdf"])
                        .save_file(),
                ) {
                    match pdf_stamp_text(
                        &src,
                        &out,
                        &self.edit_pdf_stamp,
                        50.0,
                        780.0,
                        18.0,
                        None,
                        self.edit_create_backup,
                    ) {
                        Ok(_) => self.status = format!("Stamped PDF safely saved to {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Delete Pages (e.g. 2,4):");
                ui.text_edit_singleline(&mut self.edit_pdf_delete_pages);
            });
            if ui.button("Delete Pages & Safe Save...").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_pdf_path.clone(),
                    rfd::FileDialog::new()
                        .set_file_name("trimmed.pdf")
                        .add_filter("PDF", &["pdf"])
                        .save_file(),
                ) {
                    let list: Vec<u32> = self
                        .edit_pdf_delete_pages
                        .split(',')
                        .filter_map(|s| s.trim().parse::<u32>().ok())
                        .collect();
                    match pdf_delete_pages(&src, &out, &list, self.edit_create_backup) {
                        Ok(_) => self.status = format!("Deleted pages & safely saved {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label("DOCX Editor — Format-Preserving Find & Replace");
            if ui.button("Open DOCX...").clicked() {
                self.edit_docx_path = rfd::FileDialog::new()
                    .add_filter("Word Document", &["docx"])
                    .pick_file();
            }
            if let Some(ref p) = self.edit_docx_path {
                ui.small(format!("Loaded: {}", p.display()));
            }
            ui.horizontal(|ui| {
                ui.label("Find:");
                ui.text_edit_singleline(&mut self.edit_docx_find);
                ui.label("Replace:");
                ui.text_edit_singleline(&mut self.edit_docx_replace);
            });
            if ui.button("Replace & Safe Save DOCX...").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_docx_path.clone(),
                    rfd::FileDialog::new()
                        .set_file_name("edited.docx")
                        .add_filter("Word Document", &["docx"])
                        .save_file(),
                ) {
                    match docx_find_replace(
                        &src,
                        &out,
                        &self.edit_docx_find,
                        &self.edit_docx_replace,
                        self.edit_create_backup,
                    ) {
                        Ok(n) => self.status = format!("Replaced {n} occurrence(s) & safely saved {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });
    }

    fn ui_image_tools(&mut self, ui: &mut egui::Ui) {
        ui.heading("ICO & SVG Converters (C++20 Engine)");
        ui.add_space(6.0);

        ui.group(|ui| {
            ui.label("Image -> Multi-Size ICO");
            if ui.button("Select Image...").clicked() {
                self.ico_input = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file();
            }
            if let Some(ref p) = self.ico_input {
                ui.small(p.display().to_string());
            }
            ui.horizontal(|ui| {
                ui.label("Sizes:");
                ui.text_edit_singleline(&mut self.ico_sizes);
                ui.label("Quality:");
                egui::ComboBox::from_id_salt("ico_q")
                    .selected_text(&self.ico_quality)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.ico_quality, "high".into(), "high");
                        ui.selectable_value(&mut self.ico_quality, "balanced".into(), "balanced");
                        ui.selectable_value(&mut self.ico_quality, "fast".into(), "fast");
                    });
            });
            if ui.button("Generate ICO...").clicked() {
                if let (Some(src), Some(out)) = (
                    self.ico_input.clone(),
                    rfd::FileDialog::new()
                        .set_file_name("icon.ico")
                        .add_filter("ICO", &["ico"])
                        .save_file(),
                ) {
                    let sizes: Vec<u32> = self
                        .ico_sizes
                        .split(',')
                        .filter_map(|s| s.trim().parse::<u32>().ok())
                        .collect();
                    let opts = IcoOptions {
                        sizes,
                        quality: ResizeQuality::from_str_loose(&self.ico_quality),
                    };
                    match image_to_ico(&src, &out, &opts) {
                        Ok(_) => self.status = format!("Created ICO: {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label("Image -> SVG Code");
            if ui.button("Select Image for SVG...").clicked() {
                self.svg_input = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file();
            }
            ui.horizontal(|ui| {
                ui.label("Mode:");
                egui::ComboBox::from_id_salt("svg_m")
                    .selected_text(&self.svg_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.svg_mode, "vector".into(), "vector");
                        ui.selectable_value(&mut self.svg_mode, "embed".into(), "embed");
                    });
                ui.label("Max Width:");
                ui.add(egui::DragValue::new(&mut self.svg_max_width).range(8..=256));
            });
            if ui.button("Generate & Save SVG...").clicked() {
                if let Some(src) = self.svg_input.clone() {
                    let opts = SvgOptions {
                        mode: if self.svg_mode == "embed" {
                            SvgMode::Embed
                        } else {
                            SvgMode::Vector
                        },
                        max_width: self.svg_max_width,
                        color_step: 16,
                    };
                    match image_to_svg_code(&src, &opts) {
                        Ok(svg) => {
                            self.svg_preview = svg.chars().take(1200).collect();
                            if let Some(out) = rfd::FileDialog::new()
                                .set_file_name("converted.svg")
                                .add_filter("SVG", &["svg"])
                                .save_file()
                            {
                                let _ = std::fs::write(&out, svg);
                                self.status = format!("Saved SVG: {}", out.display());
                            }
                        }
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
            if !self.svg_preview.is_empty() {
                ui.code(&self.svg_preview);
            }
        });
    }

    fn ui_documents(&mut self, ui: &mut egui::Ui) {
        ui.heading("DOCX / TXT / Markdown -> PDF");
        if ui.button("Select Document...").clicked() {
            self.doc_input = rfd::FileDialog::new()
                .add_filter("Documents", &["docx", "txt", "md"])
                .pick_file();
        }
        if let Some(ref p) = self.doc_input {
            ui.small(p.display().to_string());
        }
        ui.checkbox(&mut self.doc_use_libreoffice, "Use LibreOffice fallback when installed");
        if ui.button("Convert Document to PDF...").clicked() {
            if let (Some(src), Some(out)) = (
                self.doc_input.clone(),
                rfd::FileDialog::new()
                    .set_file_name("document.pdf")
                    .add_filter("PDF", &["pdf"])
                    .save_file(),
            ) {
                let is_docx = src
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("docx"))
                    .unwrap_or(false);
                let res = if is_docx {
                    docx_to_pdf(&src, &out, self.doc_use_libreoffice)
                } else {
                    text_to_pdf(&src, &out)
                };
                match res {
                    Ok(_) => self.status = format!("Saved PDF: {}", out.display()),
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
        }
    }

    fn ui_video_to_audio(&mut self, ui: &mut egui::Ui) {
        ui.heading("Video -> Audio (FFmpeg)");
        if ui.button("Select Video...").clicked() {
            self.vid_input = rfd::FileDialog::new()
                .add_filter("Video", &["mp4", "mkv", "webm", "mov", "avi"])
                .pick_file();
        }
        if let Some(ref p) = self.vid_input {
            ui.small(p.display().to_string());
        }
        ui.horizontal(|ui| {
            ui.label("Format:");
            egui::ComboBox::from_id_salt("aud_fmt")
                .selected_text(&self.aud_format)
                .show_ui(ui, |ui| {
                    for f in ["mp3", "aac", "m4a", "flac", "wav", "ogg", "opus"] {
                        ui.selectable_value(&mut self.aud_format, f.into(), f);
                    }
                });
            ui.label("Bitrate:");
            egui::ComboBox::from_id_salt("aud_br")
                .selected_text(&self.aud_bitrate)
                .show_ui(ui, |ui| {
                    for b in ["128k", "192k", "256k", "320k"] {
                        ui.selectable_value(&mut self.aud_bitrate, b.into(), b);
                    }
                });
            ui.label("Encoder:");
            ui.text_edit_singleline(&mut self.aud_encoder);
        });
        if ui.button("Extract Audio...").clicked() {
            if let (Some(src), Some(out)) = (
                self.vid_input.clone(),
                rfd::FileDialog::new()
                    .set_file_name(format!("audio.{}", self.aud_format))
                    .save_file(),
            ) {
                let res = AudioFormat::from_str_loose(&self.aud_format).and_then(|fmt| {
                    let enc = if self.aud_encoder.trim().is_empty() || self.aud_encoder == "auto" {
                        None
                    } else {
                        Some(self.aud_encoder.clone())
                    };
                    video_to_audio(
                        &src,
                        &out,
                        &AudioOptions {
                            format: fmt,
                            bitrate: Some(self.aud_bitrate.clone()),
                            sample_rate: Some(44100),
                            channels: Some(2),
                            encoder: enc,
                        },
                    )
                });
                match res {
                    Ok(p) => self.status = format!("Extracted audio: {}", p.display()),
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
        }
    }

    fn ui_utilities(&mut self, ui: &mut egui::Ui) {
        ui.heading("Archive, C++20 Checksums & QR Generator");
        ui.add_space(6.0);

        ui.group(|ui| {
            ui.label("C++20 File Checksums (SHA-256 & CRC32)");
            if ui.button("Select File to Hash...").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_file() {
                    match compute_file_checksums(&p) {
                        Ok(s) => {
                            self.checksum_output =
                                serde_json::to_string_pretty(&s).unwrap_or_default();
                            self.status = format!("Hashed {}", p.display());
                        }
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
            if !self.checksum_output.is_empty() {
                ui.code(&self.checksum_output);
            }
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label("ZIP Archive Pack & Extract");
            ui.horizontal(|ui| {
                if ui.button("Pack Files to ZIP...").clicked() {
                    if let (Some(files), Some(out)) = (
                        rfd::FileDialog::new().pick_files(),
                        rfd::FileDialog::new()
                            .set_file_name("archive.zip")
                            .add_filter("ZIP", &["zip"])
                            .save_file(),
                    ) {
                        match zip_create(&files, &out) {
                            Ok(_) => self.status = format!("Created ZIP: {}", out.display()),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
                if ui.button("Extract ZIP to Folder...").clicked() {
                    if let (Some(zip_file), Some(dir)) = (
                        rfd::FileDialog::new()
                            .add_filter("ZIP", &["zip"])
                            .pick_file(),
                        rfd::FileDialog::new().pick_folder(),
                    ) {
                        match zip_extract(&zip_file, &dir) {
                            Ok(f) => {
                                self.status =
                                    format!("Extracted {} file(s) to {}", f.len(), dir.display());
                            }
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
            });
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label("QR Code Generator (SVG)");
            ui.text_edit_singleline(&mut self.qr_text);
            if ui.button("Generate & Save QR SVG...").clicked() {
                if let Some(out) = rfd::FileDialog::new()
                    .set_file_name("qrcode.svg")
                    .add_filter("SVG", &["svg"])
                    .save_file()
                {
                    match generate_qr_svg(&self.qr_text).and_then(|svg| {
                        std::fs::write(&out, svg)?;
                        Ok(())
                    }) {
                        Ok(_) => self.status = format!("Saved QR code: {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });
    }

    fn ui_inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("C++20 Native File Inspector");
        if ui.button("Pick File to Analyze...").clicked() {
            if let Some(p) = rfd::FileDialog::new().pick_file() {
                match analyze_file(&p) {
                    Ok(info) => {
                        self.inspect_output =
                            serde_json::to_string_pretty(&info).unwrap_or_default();
                        self.status = format!("Analyzed {}", p.display());
                    }
                    Err(e) => self.status = format!("Error: {e}"),
                }
            }
        }
        if !self.inspect_output.is_empty() {
            ui.code(&self.inspect_output);
        }
    }

    fn ui_hardware(&mut self, ui: &mut egui::Ui) {
        ui.heading("Hardware & Environment");
        if ui.button("Refresh").clicked() {
            self.hw = collect_hardware_info();
        }
        ui.add_space(6.0);
        ui.code(serde_json::to_string_pretty(&self.hw).unwrap_or_default());
    }

    fn ui_settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("Application Settings");
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("Theme:");
            let prev = self.settings.theme;
            egui::ComboBox::from_id_salt("app_theme")
                .selected_text(format!("{:?}", self.settings.theme))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.theme, AppTheme::Dark, "Dark");
                    ui.selectable_value(&mut self.settings.theme, AppTheme::Light, "Light");
                    ui.selectable_value(&mut self.settings.theme, AppTheme::Midnight, "Midnight");
                });
            if self.settings.theme != prev {
                apply_theme(ctx, self.settings.theme);
            }
        });

        ui.checkbox(
            &mut self.settings.autostart,
            "Launch OmniConvert automatically at OS login (Windows Registry / Linux XDG)",
        );
        ui.checkbox(&mut self.settings.start_minimized, "Start minimized");

        ui.horizontal(|ui| {
            ui.label("Default Output Folder:");
            ui.text_edit_singleline(&mut self.settings.default_output_dir);
            if ui.button("Browse...").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.settings.default_output_dir = dir.display().to_string();
                }
            }
        });

        ui.add_space(10.0);
        if ui.button("Save & Apply Settings").clicked() {
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("omni-gui"));
            let res = save_settings(&self.settings)
                .and_then(|_| apply_autostart(self.settings.autostart, &exe));
            match res {
                Ok(_) => self.status = "Settings saved and OS startup updated.".into(),
                Err(e) => self.status = format!("Error saving settings: {e}"),
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "OmniConvert — by SyntX34",
        options,
        Box::new(|cc| Ok(Box::new(OmniGuiApp::new(cc)))),
    )
}
