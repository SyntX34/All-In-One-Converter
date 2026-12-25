#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
use eframe::egui::{Color32, CornerRadius, FontId, Margin, RichText, Stroke, TextStyle, Vec2};
use omni_core::archive_tools::{compute_file_checksums, zip_create, zip_extract};
use omni_core::data_tools::generate_qr_svg;
use omni_core::doc_editor::docx_find_replace;
use omni_core::doc_pdf::{docx_to_pdf, preview_docx_text, text_to_pdf};
use omni_core::image_pdf::images_to_pdf_with_layout;
use omni_core::image_tools::{
    image_to_ico, image_to_svg_code, IcoOptions, ResizeQuality, SvgMode, SvgOptions,
};
use omni_core::media::{video_to_audio, AudioFormat, AudioOptions};
use omni_core::native::analyze_file;
use omni_core::ocr::{clean_document_image, extract_text_from_image, DocCleanMode, DocScanOptions};
use omni_core::pdf_editor::{
    pdf_delete_pages, pdf_set_metadata, pdf_stamp_text, PdfMetadataUpdate,
};
use omni_core::pdf_tools::{merge_pdfs, parse_page_ranges, pdf_info, split_pdf, SplitMode};
use omni_core::pdf_writer::{FitMode, ImagePdfLayout, PageSize};
use omni_core::settings::{apply_autostart, load_settings, save_settings, AppSettings, AppTheme};
use omni_core::sysinfo_probe::{
    collect_hardware_info, sample_self_process, HardwareInfo, ProcessSnapshot,
};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct ProgressState {
    running: bool,
    fraction: f32,
    message: String,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            running: false,
            fraction: 0.0,
            message: "Ready — OmniConvert v0.2.0 by SyntX34".to_string(),
        }
    }
}

const ACCENT: Color32 = Color32::from_rgb(59, 130, 246);
const ACCENT_HOVER: Color32 = Color32::from_rgb(37, 99, 235);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    OcrAndScan,
    ImagesToPdf,
    PdfTools,
    Editor,
    ImageTools,
    Documents,
    VideoToAudio,
    Utilities,
    Inspector,
    Hardware,
    ProcessViewer,
    Settings,
}

struct OmniGuiApp {
    tab: Tab,
    settings: AppSettings,
    hw: HardwareInfo,
    status: String,
    progress: Arc<Mutex<ProgressState>>,

    img_inputs: Vec<PathBuf>,
    pdf_page_size: String,
    pdf_fit_mode: String,
    pdf_landscape: bool,
    pdf_margin: f32,

    pdf_merge_inputs: Vec<PathBuf>,
    pdf_split_input: Option<PathBuf>,
    pdf_split_mode: String,
    pdf_split_spec: String,

    ico_input: Option<PathBuf>,
    ico_sizes: String,
    ico_quality: String,
    svg_input: Option<PathBuf>,
    svg_mode: String,
    svg_max_width: u32,
    svg_preview: String,

    doc_input: Option<PathBuf>,
    doc_use_libreoffice: bool,

    vid_input: Option<PathBuf>,
    aud_format: String,
    aud_bitrate: String,

    inspect_output: String,
    checksum_output: String,
    qr_text: String,

    edit_pdf_path: Option<PathBuf>,
    edit_pdf_title: String,
    edit_pdf_author: String,
    edit_pdf_stamp: String,
    edit_pdf_delete_pages: String,
    edit_docx_path: Option<PathBuf>,
    edit_docx_find: String,
    edit_docx_replace: String,
    edit_create_backup: bool,

    /* Integrated Zoomable Previewer */
    preview_path: Option<PathBuf>,
    preview_meta: String,
    preview_text: String,
    preview_texture: Option<egui::TextureHandle>,
    preview_dims: Option<(u32, u32)>,
    preview_zoom: f32,

    /* OCR & Paper Shadow Remover */
    scan_input: Option<PathBuf>,
    scan_mode: String,
    scan_sensitivity: f32,
    scan_invert: bool,
    ocr_input: Option<PathBuf>,
    ocr_lang: String,
    ocr_preprocess: bool,
    ocr_output: String,

    /* Live Process Viewer */
    proc_sys: sysinfo::System,
    proc_last_sample: Instant,
    proc_snap: ProcessSnapshot,
    proc_peak_ram_mb: f64,
    proc_mem_history: VecDeque<f32>,
    proc_cpu_history: VecDeque<f32>,
    high_perf_mode: bool,
}

impl OmniGuiApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = load_settings();
        configure_style(&cc.egui_ctx, settings.theme);

        let pdf_page_size = settings.default_pdf_page_size.clone();
        let aud_format = settings.default_audio_format.clone();
        let aud_bitrate = settings.default_audio_bitrate.clone();

        Self {
            tab: Tab::ImagesToPdf,
            settings,
            hw: collect_hardware_info(),
            status: "Ready — OmniConvert v0.2.0 by SyntX34".to_string(),
            progress: Arc::new(Mutex::new(ProgressState::default())),
            img_inputs: Vec::new(),
            pdf_page_size,
            pdf_fit_mode: "cover".to_string(),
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
            preview_path: None,
            preview_meta: String::new(),
            preview_text: String::new(),
            preview_texture: None,
            preview_dims: None,
            preview_zoom: 1.0,
            scan_input: None,
            scan_mode: "bw".to_string(),
            scan_sensitivity: 0.14,
            scan_invert: false,
            ocr_input: None,
            ocr_lang: "eng".to_string(),
            ocr_preprocess: true,
            ocr_output: String::new(),
            proc_sys: sysinfo::System::new(),
            proc_last_sample: Instant::now() - Duration::from_secs(2),
            proc_snap: ProcessSnapshot {
                pid: std::process::id(),
                name: "OmniConvert".to_string(),
                cpu_percent: 0.0,
                memory_mb: 0.0,
                virtual_memory_mb: 0.0,
                run_time_secs: 0,
            },
            proc_peak_ram_mb: 0.0,
            proc_mem_history: VecDeque::with_capacity(60),
            proc_cpu_history: VecDeque::with_capacity(60),
            high_perf_mode: false,
        }
    }
}

fn configure_style(ctx: &egui::Context, theme: AppTheme) {
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, FontId::proportional(24.0)),
        (TextStyle::Name("Section".into()), FontId::proportional(17.0)),
        (TextStyle::Body, FontId::proportional(15.0)),
        (TextStyle::Monospace, FontId::monospace(13.5)),
        (TextStyle::Button, FontId::proportional(14.5)),
        (TextStyle::Small, FontId::proportional(12.5)),
    ]
    .into();

    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(16.0, 9.0);
    style.spacing.interact_size = Vec2::new(48.0, 34.0);
    style.spacing.combo_width = 150.0;

    let mut v = match theme {
        AppTheme::Light => {
            let mut l = egui::Visuals::light();
            l.panel_fill = Color32::from_rgb(245, 247, 250);
            l.window_fill = Color32::from_rgb(255, 255, 255);
            l.extreme_bg_color = Color32::from_rgb(255, 255, 255);
            l
        }
        AppTheme::Dark => {
            let mut d = egui::Visuals::dark();
            d.panel_fill = Color32::from_rgb(17, 19, 24);
            d.window_fill = Color32::from_rgb(24, 27, 35);
            d.extreme_bg_color = Color32::from_rgb(13, 15, 20);
            d.widgets.inactive.bg_fill = Color32::from_rgb(33, 38, 49);
            d.widgets.hovered.bg_fill = Color32::from_rgb(45, 52, 66);
            d.widgets.active.bg_fill = ACCENT;
            d
        }
        AppTheme::Midnight => {
            let mut m = egui::Visuals::dark();
            m.panel_fill = Color32::from_rgb(10, 14, 26);
            m.window_fill = Color32::from_rgb(16, 22, 38);
            m.extreme_bg_color = Color32::from_rgb(7, 10, 19);
            m.widgets.inactive.bg_fill = Color32::from_rgb(25, 34, 56);
            m.widgets.hovered.bg_fill = Color32::from_rgb(36, 48, 78);
            m.widgets.active.bg_fill = ACCENT;
            m
        }
    };

    v.selection.bg_fill = ACCENT;
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.window_corner_radius = CornerRadius::same(10);

    style.visuals = v;
    ctx.set_style(style);
}

fn card_frame(theme: AppTheme) -> egui::Frame {
    let (fill, stroke) = match theme {
        AppTheme::Light => (Color32::WHITE, Stroke::new(1.0_f32, Color32::from_rgb(220, 225, 232))),
        AppTheme::Dark => (Color32::from_rgb(24, 27, 35), Stroke::new(1.0_f32, Color32::from_rgb(44, 50, 64))),
        AppTheme::Midnight => (Color32::from_rgb(16, 22, 38), Stroke::new(1.0_f32, Color32::from_rgb(35, 48, 76))),
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(20))
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
        .fill(ACCENT)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(160.0, 38.0));
    ui.add(btn)
}

fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(125.0, 36.0));
    ui.add(btn)
}

/* Derives a default export filename from the imported file stem (e.g. photo.png -> photo.pdf). */
fn default_export_name(input: Option<&PathBuf>, fallback: &str, ext: &str) -> String {
    let stem = input
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback);
    format!("{stem}.{ext}")
}

impl eframe::App for OmniGuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        /* Handle OS drag-and-drop files onto the window and route to the active tab. */
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            match self.tab {
                Tab::ImagesToPdf => {
                    let count = dropped.len();
                    self.img_inputs.extend(dropped);
                    self.status = format!("Added {count} dropped image(s).");
                }
                Tab::PdfTools => {
                    if dropped.len() == 1 {
                        self.pdf_split_input = dropped.into_iter().next();
                        self.status = "Loaded dropped PDF for splitting.".into();
                    } else {
                        let count = dropped.len();
                        self.pdf_merge_inputs.extend(dropped);
                        self.status = format!("Queued {count} dropped PDF(s) for merging.");
                    }
                }
                Tab::OcrAndScan => {
                    if let Some(first) = dropped.into_iter().next() {
                        self.scan_input = Some(first.clone());
                        self.ocr_input = Some(first.clone());
                        self.load_preview(ctx, first);
                    }
                }
                Tab::Inspector => {
                    if let Some(first) = dropped.into_iter().next() {
                        if let Ok(info) = omni_core::metadata::inspect_deep_file_details(&first) {
                            self.inspect_output = serde_json::to_string_pretty(&info).unwrap_or_default();
                            self.status = format!("Inspected {}", first.display());
                        }
                    }
                }
                _ => {
                    if let Some(first) = dropped.into_iter().next() {
                        self.tab = Tab::Editor;
                        self.load_preview(ctx, first);
                    }
                }
            }
        }

        let theme = self.settings.theme;

        egui::SidePanel::left("nav_panel")
            .resizable(false)
            .exact_width(235.0)
            .frame(
                egui::Frame::new()
                    .fill(match theme {
                        AppTheme::Light => Color32::from_rgb(236, 240, 246),
                        AppTheme::Dark => Color32::from_rgb(13, 15, 20),
                        AppTheme::Midnight => Color32::from_rgb(8, 11, 21),
                    })
                    .inner_margin(Margin::symmetric(14, 18)),
            )
            .show(ctx, |ui| {
                ui.label(RichText::new("OmniConvert").size(22.0).strong());
                ui.label(RichText::new("v0.4.0 • by SyntX34").size(12.5).weak());
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(8.0);

                let nav = [
                    (Tab::OcrAndScan, "OCR & Doc Scanner"),
                    (Tab::ImagesToPdf, "Images  ->  1 PDF"),
                    (Tab::PdfTools, "PDF Split & Merge"),
                    (Tab::Editor, "PDF & Doc Editor"),
                    (Tab::ImageTools, "ICO & SVG Tools"),
                    (Tab::Documents, "DOCX / TXT -> PDF"),
                    (Tab::VideoToAudio, "Video -> Audio"),
                    (Tab::Utilities, "ZIP, Hash & QR"),
                    (Tab::Inspector, "C++20 Inspector"),
                    (Tab::Hardware, "Hardware Info"),
                    (Tab::ProcessViewer, "Process Viewer"),
                    (Tab::Settings, "Settings"),
                ];

                for (t, label) in nav {
                    let selected = self.tab == t;
                    let fill = if selected { ACCENT } else { Color32::TRANSPARENT };
                    let text_color = if selected {
                        Color32::WHITE
                    } else if theme == AppTheme::Light {
                        Color32::from_rgb(35, 42, 54)
                    } else {
                        Color32::from_rgb(205, 212, 224)
                    };
                    let btn = egui::Button::new(RichText::new(label).color(text_color).size(14.5))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(205.0, 36.0));
                    if ui.add(btn).clicked() {
                        self.tab = t;
                    }
                }
            });

        let (is_running, prog_frac, prog_msg) = {
            let p = self.progress.lock().unwrap();
            (p.running, p.fraction, p.message.clone())
        };
        if is_running {
            ctx.request_repaint();
        }

        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(40.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if is_running {
                        ui.spinner();
                        ui.add(
                            egui::ProgressBar::new(prog_frac)
                                .desired_width(180.0)
                                .show_percentage()
                                .animate(true),
                        );
                        ui.label(RichText::new(&prog_msg).size(13.0));
                    } else {
                        ui.label(RichText::new(&self.status).size(13.0));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Apache-2.0 • Copyright SyntX34")
                                .size(12.0)
                                .weak(),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(Margin::same(26)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(860.0);
                    match self.tab {
                        Tab::OcrAndScan => self.ui_ocr_and_scan(ctx, ui),
                        Tab::ImagesToPdf => self.ui_images_to_pdf(ctx, ui),
                        Tab::PdfTools => self.ui_pdf_tools(ctx, ui),
                        Tab::Editor => self.ui_editor(ctx, ui),
                        Tab::ImageTools => self.ui_image_tools(ctx, ui),
                        Tab::Documents => self.ui_documents(ctx, ui),
                        Tab::VideoToAudio => self.ui_video_to_audio(ui),
                        Tab::Utilities => self.ui_utilities(ui),
                        Tab::Inspector => self.ui_inspector(ui),
                        Tab::Hardware => self.ui_hardware(ui),
                        Tab::ProcessViewer => self.ui_process_viewer(ctx, ui),
                        Tab::Settings => self.ui_settings(ctx, ui),
                    }
                });
            });

        let _ = ACCENT_HOVER;
    }
}

impl OmniGuiApp {
    fn load_preview(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.preview_texture = None;
        self.preview_dims = None;
        self.preview_text.clear();

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let analysis = analyze_file(&path).ok();
        let fmt_label = analysis
            .as_ref()
            .map(|a| format!("{} ({} bytes, entropy {:.2})", a.format.to_uppercase(), a.size_bytes, a.entropy))
            .unwrap_or_else(|| "Unknown".to_string());

        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "ico") {
            match image::open(&path) {
                Ok(img) => {
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        rgba.as_raw(),
                    );
                    let tex = ctx.load_texture("omni_preview", color_img, egui::TextureOptions::LINEAR);
                    self.preview_texture = Some(tex);
                    self.preview_dims = Some((w, h));
                    self.preview_meta = format!("{fmt_label} • {w}×{h} px");
                }
                Err(e) => self.preview_text = format!("Image preview error: {e}"),
            }
        } else if ext == "pdf" {
            match pdf_info(&path) {
                Ok(info) => {
                    self.preview_meta = format!("{fmt_label} • PDF {} • {} page(s)", info.version, info.page_count);
                    let tmp_txt = std::env::temp_dir().join("omni_preview_pdf.txt");
                    if let Ok(txt) = omni_core::pdf_tools::pdf_extract_text(&path, &tmp_txt) {
                        self.preview_text = txt.chars().take(4000).collect();
                        let _ = std::fs::remove_file(tmp_txt);
                    } else {
                        self.preview_text = "(No extractable text stream — likely scanned/image PDF)".into();
                    }
                }
                Err(e) => self.preview_text = format!("PDF preview error: {e}"),
            }
        } else if ext == "docx" {
            self.preview_meta = format!("{fmt_label} • Word Document");
            match preview_docx_text(&path) {
                Ok(txt) => self.preview_text = txt.chars().take(4000).collect(),
                Err(e) => self.preview_text = format!("DOCX preview error: {e}"),
            }
        } else {
            self.preview_meta = fmt_label;
            match std::fs::read_to_string(&path) {
                Ok(txt) => self.preview_text = txt.chars().take(4000).collect(),
                Err(_) => self.preview_text = "(Binary file — use C++20 Inspector for detailed header/entropy analysis)".into(),
            }
        }

        self.status = format!("Previewing {}", path.display());
        self.preview_path = Some(path);
    }

    /* Reusable zoomable & pannable preview canvas embedded directly inside Editor / Scanner. */
    fn ui_zoomable_preview(&mut self, ui: &mut egui::Ui) {
        if self.preview_path.is_none() {
            return;
        }
        ui.add_space(14.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Live Preview").size(16.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fit").clicked() {
                        self.preview_zoom = 1.0;
                    }
                    if ui.button("+").clicked() {
                        self.preview_zoom = (self.preview_zoom + 0.25).min(4.0);
                    }
                    ui.add(egui::Slider::new(&mut self.preview_zoom, 0.25..=4.0).show_value(false));
                    if ui.button("-").clicked() {
                        self.preview_zoom = (self.preview_zoom - 0.25).max(0.25);
                    }
                    ui.label(RichText::new(format!("{}%", (self.preview_zoom * 100.0).round() as i32)).weak());
                });
            });
            if let Some(ref p) = self.preview_path {
                ui.label(RichText::new(format!("{} • {}", p.display(), self.preview_meta)).size(12.5).weak());
            }
            ui.separator();

            if let Some(ref tex) = self.preview_texture {
                let (w, h) = self.preview_dims.unwrap_or((400, 300));
                let base_scale = (740.0_f32 / w as f32).min(400.0_f32 / h as f32).min(1.0);
                let final_size = Vec2::new(
                    w as f32 * base_scale * self.preview_zoom,
                    h as f32 * base_scale * self.preview_zoom,
                );
                egui::ScrollArea::both()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        ui.image((tex.id(), final_size));
                    });
            } else if !self.preview_text.is_empty() {
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    ui.code(&self.preview_text);
                });
            }
        });
    }

    fn ui_ocr_and_scan(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("OCR & Paper Shadow Remover (C++20)");
        ui.label(RichText::new("Clean photographed paper shadows for A4 printing, invert colors, or extract text in any language.").weak());
        ui.add_space(12.0);

        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("Paper Shadow & Background Remover (A4 Print Ready)").size(17.0).strong());
            if secondary_button(ui, "Select Photo/Scan").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Images", &["jpg", "jpeg", "png", "webp", "bmp", "tiff"])
                    .pick_file()
                {
                    self.scan_input = Some(p.clone());
                    self.load_preview(ctx, p);
                }
            }
            if let Some(ref p) = self.scan_input {
                ui.label(RichText::new(p.display().to_string()).weak());
            }
            ui.horizontal(|ui| {
                ui.label("Mode:");
                egui::ComboBox::from_id_salt("scan_mode")
                    .selected_text(&self.scan_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.scan_mode, "bw".into(), "Pure B&W Print (Remove Shadow)");
                        ui.selectable_value(&mut self.scan_mode, "soft".into(), "Soft Whiten (Keep Colors)");
                        ui.selectable_value(&mut self.scan_mode, "invert".into(), "Invert Colors Only");
                    });
                ui.checkbox(&mut self.scan_invert, "Invert Colors");
            });
            ui.horizontal(|ui| {
                ui.label("Shadow Sensitivity:");
                ui.add(egui::Slider::new(&mut self.scan_sensitivity, 0.04..=0.35));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "Save Clean A4 PDF").clicked() {
                    let default_name = default_export_name(self.scan_input.as_ref(), "scanned_a4", "pdf");
                    if let (Some(src), Some(out)) = (
                        self.scan_input.clone(),
                        rfd::FileDialog::new().set_file_name(&default_name).add_filter("PDF", &["pdf"]).save_file(),
                    ) {
                        let opts = DocScanOptions {
                            mode: DocCleanMode::from_str_loose(&self.scan_mode),
                            window_radius: 24,
                            sensitivity: self.scan_sensitivity,
                            invert: self.scan_invert,
                            export_a4_pdf: true,
                        };
                        match clean_document_image(&src, &out, &opts) {
                            Ok(_) => self.status = format!("Saved clean A4 PDF: {}", out.display()),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
                if secondary_button(ui, "Save Clean PNG").clicked() {
                    let default_name = default_export_name(self.scan_input.as_ref(), "scanned_clean", "png");
                    if let (Some(src), Some(out)) = (
                        self.scan_input.clone(),
                        rfd::FileDialog::new().set_file_name(&default_name).add_filter("PNG", &["png"]).save_file(),
                    ) {
                        let opts = DocScanOptions {
                            mode: DocCleanMode::from_str_loose(&self.scan_mode),
                            window_radius: 24,
                            sensitivity: self.scan_sensitivity,
                            invert: self.scan_invert,
                            export_a4_pdf: false,
                        };
                        match clean_document_image(&src, &out, &opts) {
                            Ok(_) => self.status = format!("Saved clean image: {}", out.display()),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
            });
        });

        ui.add_space(16.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("Image -> Text (Multi-Language OCR)").size(17.0).strong());
            if secondary_button(ui, "Select Image for OCR").clicked() {
                self.ocr_input = rfd::FileDialog::new()
                    .add_filter("Images", &["jpg", "jpeg", "png", "webp", "bmp", "tiff"])
                    .pick_file();
            }
            if let Some(ref p) = self.ocr_input {
                ui.label(RichText::new(p.display().to_string()).weak());
            }
            ui.horizontal(|ui| {
                ui.label("Languages (e.g. eng, eng+nep, hin, jpn, chi_sim):");
                ui.text_edit_singleline(&mut self.ocr_lang);
            });
            ui.checkbox(&mut self.ocr_preprocess, "Auto-remove paper shadows in C++20 before OCR");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "Extract Text").clicked() {
                    if let Some(src) = self.ocr_input.clone() {
                        match extract_text_from_image(&src, &self.ocr_lang, self.ocr_preprocess) {
                            Ok(txt) => {
                                self.ocr_output = txt;
                                self.status = "OCR text extraction complete.".into();
                            }
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
                if !self.ocr_output.is_empty() && secondary_button(ui, "Save .txt").clicked() {
                    let default_name = default_export_name(self.ocr_input.as_ref(), "extracted", "txt");
                    if let Some(out) = rfd::FileDialog::new().set_file_name(&default_name).add_filter("Text", &["txt"]).save_file() {
                        let _ = std::fs::write(&out, &self.ocr_output);
                        self.status = format!("Saved OCR text to {}", out.display());
                    }
                }
            });
            if !self.ocr_output.is_empty() {
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    ui.code(&self.ocr_output);
                });
            }
        });

        self.ui_zoomable_preview(ui);
    }

    fn ui_images_to_pdf(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("Multiple Images -> 1 PDF");
        ui.label(RichText::new("Combine JPEG, PNG, WebP, BMP, or TIFF images into one configurable PDF.").weak());
        ui.add_space(14.0);

        card_frame(self.settings.theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                if secondary_button(ui, "+ Add Images").clicked() {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("Images", &["jpg", "jpeg", "png", "webp", "bmp", "tiff"])
                        .pick_files()
                    {
                        if let Some(first) = files.first().cloned() {
                            self.load_preview(ctx, first);
                        }
                        self.img_inputs.extend(files);
                    }
                }
                if secondary_button(ui, "Clear List").clicked() {
                    self.img_inputs.clear();
                }
                ui.label(RichText::new(format!("{} image(s) queued", self.img_inputs.len())).strong());
            });

            if !self.img_inputs.is_empty() {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        for p in &self.img_inputs {
                            ui.label(RichText::new(p.display().to_string()).size(13.0));
                        }
                    });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Page Size:");
                egui::ComboBox::from_id_salt("pdf_ps")
                    .selected_text(&self.pdf_page_size)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.pdf_page_size, "auto".into(), "Auto");
                        ui.selectable_value(&mut self.pdf_page_size, "a4".into(), "A4");
                        ui.selectable_value(&mut self.pdf_page_size, "letter".into(), "Letter");
                    });
                ui.add_space(10.0);
                ui.label("Fit:");
                egui::ComboBox::from_id_salt("pdf_fit")
                    .selected_text(&self.pdf_fit_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.pdf_fit_mode, "cover".into(), "Fill Page (No Borders)");
                        ui.selectable_value(&mut self.pdf_fit_mode, "contain".into(), "Fit Inside");
                        ui.selectable_value(&mut self.pdf_fit_mode, "stretch".into(), "Stretch");
                    });
                ui.add_space(10.0);
                ui.checkbox(&mut self.pdf_landscape, "Landscape");
                ui.add_space(10.0);
                ui.label("Margin (pt):");
                ui.add(egui::DragValue::new(&mut self.pdf_margin).range(0.0..=144.0));
            });

            ui.add_space(14.0);
            if primary_button(ui, "Convert to PDF").clicked() {
                if self.img_inputs.is_empty() {
                    self.status = "Select at least one image first.".into();
                    return;
                }
                let default_name = default_export_name(self.img_inputs.first(), "converted", "pdf");
                if let Some(out) = rfd::FileDialog::new()
                    .set_file_name(&default_name)
                    .add_filter("PDF", &["pdf"])
                    .save_file()
                {
                    let layout = ImagePdfLayout {
                        page_size: PageSize::from_str_loose(&self.pdf_page_size),
                        fit_mode: FitMode::from_str_loose(&self.pdf_fit_mode),
                        landscape: self.pdf_landscape,
                        margin_pt: self.pdf_margin,
                    };
                    let inputs = self.img_inputs.clone();
                    let prog = self.progress.clone();
                    if let Ok(mut p) = prog.lock() {
                        p.running = true;
                        p.fraction = 0.25;
                        p.message = format!("Converting {} image(s) to PDF...", inputs.len());
                    }
                    std::thread::spawn(move || {
                        let res = images_to_pdf_with_layout(&inputs, &out, layout);
                        if let Ok(mut p) = prog.lock() {
                            p.running = false;
                            p.fraction = 1.0;
                            p.message = match res {
                                Ok(_) => format!("Saved PDF to {}", out.display()),
                                Err(e) => format!("Error: {e}"),
                            };
                        }
                    });
                    self.status = "Conversion running in background...".into();
                }
            }
        });

        self.ui_zoomable_preview(ui);
    }

    fn ui_pdf_tools(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("PDF Split & Merge");
        ui.add_space(12.0);

        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("Split 1 Multi-Page PDF -> Multiple PDFs").size(17.0).strong());
            ui.add_space(6.0);
            if secondary_button(ui, "Select Source PDF").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                    self.pdf_split_input = Some(p.clone());
                    self.load_preview(ctx, p);
                }
            }
            if let Some(ref p) = self.pdf_split_input {
                ui.label(RichText::new(format!("Source: {}", p.display())).weak());
            }
            ui.horizontal(|ui| {
                ui.label("Mode:");
                egui::ComboBox::from_id_salt("split_mode")
                    .selected_text(&self.pdf_split_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.pdf_split_mode, "each".into(), "Every Page");
                        ui.selectable_value(&mut self.pdf_split_mode, "chunk".into(), "Fixed Chunk");
                        ui.selectable_value(&mut self.pdf_split_mode, "ranges".into(), "Custom Ranges");
                    });
                if self.pdf_split_mode != "each" {
                    ui.label("Spec:");
                    ui.text_edit_singleline(&mut self.pdf_split_spec);
                }
            });
            ui.add_space(8.0);
            if primary_button(ui, "Split into Folder").clicked() {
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
                        Ok(files) => self.status = format!("Created {} PDFs in {}", files.len(), dir.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        ui.add_space(16.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("Merge Multiple PDFs -> 1 PDF").size(17.0).strong());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if secondary_button(ui, "+ Add PDFs").clicked() {
                    if let Some(files) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_files() {
                        self.pdf_merge_inputs.extend(files);
                    }
                }
                if secondary_button(ui, "Clear").clicked() {
                    self.pdf_merge_inputs.clear();
                }
                ui.label(RichText::new(format!("{} PDF(s) queued", self.pdf_merge_inputs.len())).strong());
            });
            ui.add_space(8.0);
            if primary_button(ui, "Merge PDFs").clicked() && !self.pdf_merge_inputs.is_empty() {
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

        self.ui_zoomable_preview(ui);
    }

    fn ui_editor(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("PDF & Document Editor");
        ui.checkbox(&mut self.edit_create_backup, "Create .bak backup automatically when overwriting");
        ui.add_space(10.0);

        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("PDF Editor — Metadata, Watermark Stamp & Delete Pages").size(17.0).strong());
            if secondary_button(ui, "Open PDF").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                    self.edit_pdf_path = Some(p.clone());
                    self.load_preview(ctx, p);
                }
            }
            if let Some(ref p) = self.edit_pdf_path {
                ui.label(RichText::new(format!("Loaded: {}", p.display())).weak());
            }
            ui.horizontal(|ui| {
                ui.label("Title:");
                ui.text_edit_singleline(&mut self.edit_pdf_title);
                ui.label("Author:");
                ui.text_edit_singleline(&mut self.edit_pdf_author);
            });
            if primary_button(ui, "Save Metadata").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_pdf_path.clone(),
                    rfd::FileDialog::new().set_file_name("edited.pdf").add_filter("PDF", &["pdf"]).save_file(),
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
                ui.label("Stamp Text:");
                ui.text_edit_singleline(&mut self.edit_pdf_stamp);
            });
            if primary_button(ui, "Apply Stamp").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_pdf_path.clone(),
                    rfd::FileDialog::new().set_file_name("stamped.pdf").add_filter("PDF", &["pdf"]).save_file(),
                ) {
                    match pdf_stamp_text(&src, &out, &self.edit_pdf_stamp, 50.0, 780.0, 18.0, None, self.edit_create_backup) {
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
            if secondary_button(ui, "Delete Pages").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_pdf_path.clone(),
                    rfd::FileDialog::new().set_file_name("trimmed.pdf").add_filter("PDF", &["pdf"]).save_file(),
                ) {
                    let list: Vec<u32> = self.edit_pdf_delete_pages.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    match pdf_delete_pages(&src, &out, &list, self.edit_create_backup) {
                        Ok(_) => self.status = format!("Deleted pages & safely saved {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        ui.add_space(16.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("DOCX Editor — Format-Preserving Find & Replace").size(17.0).strong());
            if secondary_button(ui, "Open DOCX").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Word Document", &["docx"]).pick_file() {
                    self.edit_docx_path = Some(p.clone());
                    self.load_preview(ctx, p);
                }
            }
            if let Some(ref p) = self.edit_docx_path {
                ui.label(RichText::new(format!("Loaded: {}", p.display())).weak());
            }
            ui.horizontal(|ui| {
                ui.label("Find:");
                ui.text_edit_singleline(&mut self.edit_docx_find);
                ui.label("Replace:");
                ui.text_edit_singleline(&mut self.edit_docx_replace);
            });
            if primary_button(ui, "Replace & Save DOCX").clicked() {
                if let (Some(src), Some(out)) = (
                    self.edit_docx_path.clone(),
                    rfd::FileDialog::new().set_file_name("edited.docx").add_filter("Word Document", &["docx"]).save_file(),
                ) {
                    match docx_find_replace(&src, &out, &self.edit_docx_find, &self.edit_docx_replace, self.edit_create_backup) {
                        Ok(n) => self.status = format!("Replaced {n} occurrence(s) & safely saved {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        self.ui_zoomable_preview(ui);
    }

    fn ui_image_tools(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("ICO & SVG Converters (C++20 Engine)");
        ui.add_space(12.0);

        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("Image -> Multi-Size ICO").size(17.0).strong());
            if secondary_button(ui, "Select Image").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"]).pick_file() {
                    self.ico_input = Some(p.clone());
                    self.load_preview(ctx, p);
                }
            }
            if let Some(ref p) = self.ico_input {
                ui.label(RichText::new(p.display().to_string()).weak());
            }
            ui.horizontal(|ui| {
                ui.label("Sizes:");
                ui.text_edit_singleline(&mut self.ico_sizes);
                ui.label("Quality:");
                egui::ComboBox::from_id_salt("ico_q")
                    .selected_text(&self.ico_quality)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.ico_quality, "high".into(), "High");
                        ui.selectable_value(&mut self.ico_quality, "balanced".into(), "Balanced");
                        ui.selectable_value(&mut self.ico_quality, "fast".into(), "Fast");
                    });
            });
            if primary_button(ui, "Generate ICO").clicked() {
                let default_name = default_export_name(self.ico_input.as_ref(), "icon", "ico");
                if let (Some(src), Some(out)) = (
                    self.ico_input.clone(),
                    rfd::FileDialog::new().set_file_name(&default_name).add_filter("ICO", &["ico"]).save_file(),
                ) {
                    let sizes: Vec<u32> = self.ico_sizes.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    let opts = IcoOptions { sizes, quality: ResizeQuality::from_str_loose(&self.ico_quality) };
                    match image_to_ico(&src, &out, &opts) {
                        Ok(_) => self.status = format!("Created ICO: {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        ui.add_space(16.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("Image -> SVG Code").size(17.0).strong());
            if secondary_button(ui, "Select Image").clicked() {
                self.svg_input = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"]).pick_file();
            }
            ui.horizontal(|ui| {
                ui.label("Mode:");
                egui::ComboBox::from_id_salt("svg_m")
                    .selected_text(&self.svg_mode)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.svg_mode, "vector".into(), "Vector (<rect>)");
                        ui.selectable_value(&mut self.svg_mode, "embed".into(), "Embed (Data URI)");
                    });
                ui.label("Max Width:");
                ui.add(egui::DragValue::new(&mut self.svg_max_width).range(8..=256));
            });
            if primary_button(ui, "Generate SVG").clicked() {
                if let Some(src) = self.svg_input.clone() {
                    let opts = SvgOptions {
                        mode: if self.svg_mode == "embed" { SvgMode::Embed } else { SvgMode::Vector },
                        max_width: self.svg_max_width,
                        color_step: 16,
                    };
                    match image_to_svg_code(&src, &opts) {
                        Ok(svg) => {
                            self.svg_preview = svg.chars().take(1000).collect();
                            let default_name = default_export_name(Some(&src), "converted", "svg");
                            if let Some(out) = rfd::FileDialog::new().set_file_name(&default_name).add_filter("SVG", &["svg"]).save_file() {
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

        self.ui_zoomable_preview(ui);
    }

    fn ui_documents(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("DOCX / TXT / Markdown -> PDF");
        ui.add_space(12.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            if secondary_button(ui, "Select Document").clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Documents", &["docx", "txt", "md"]).pick_file() {
                    self.doc_input = Some(p.clone());
                    self.load_preview(ctx, p);
                }
            }
            if let Some(ref p) = self.doc_input {
                ui.label(RichText::new(p.display().to_string()).weak());
            }
            ui.checkbox(&mut self.doc_use_libreoffice, "Use LibreOffice fallback when installed");
            ui.add_space(8.0);
            if primary_button(ui, "Convert to PDF").clicked() {
                let default_name = default_export_name(self.doc_input.as_ref(), "document", "pdf");
                if let (Some(src), Some(out)) = (
                    self.doc_input.clone(),
                    rfd::FileDialog::new().set_file_name(&default_name).add_filter("PDF", &["pdf"]).save_file(),
                ) {
                    let is_docx = src.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("docx")).unwrap_or(false);
                    let res = if is_docx { docx_to_pdf(&src, &out, self.doc_use_libreoffice) } else { text_to_pdf(&src, &out) };
                    match res {
                        Ok(_) => self.status = format!("Saved PDF: {}", out.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });

        self.ui_zoomable_preview(ui);
    }

    fn ui_video_to_audio(&mut self, ui: &mut egui::Ui) {
        ui.heading("Video -> Audio (FFmpeg)");
        ui.add_space(12.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            if secondary_button(ui, "Select Video").clicked() {
                self.vid_input = rfd::FileDialog::new().add_filter("Video", &["mp4", "mkv", "webm", "mov", "avi"]).pick_file();
            }
            if let Some(ref p) = self.vid_input {
                ui.label(RichText::new(p.display().to_string()).weak());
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
            });
            ui.add_space(8.0);
            if primary_button(ui, "Extract Audio").clicked() {
                let default_name = default_export_name(self.vid_input.as_ref(), "audio", &self.aud_format);
                if let (Some(src), Some(out)) = (
                    self.vid_input.clone(),
                    rfd::FileDialog::new().set_file_name(&default_name).save_file(),
                ) {
                    let res = AudioFormat::from_str_loose(&self.aud_format).and_then(|fmt| {
                        video_to_audio(&src, &out, &AudioOptions {
                            format: fmt,
                            bitrate: Some(self.aud_bitrate.clone()),
                            sample_rate: Some(44100),
                            channels: Some(2),
                            encoder: None,
                        })
                    });
                    match res {
                        Ok(p) => self.status = format!("Extracted audio: {}", p.display()),
                        Err(e) => self.status = format!("Error: {e}"),
                    }
                }
            }
        });
    }

    fn ui_utilities(&mut self, ui: &mut egui::Ui) {
        ui.heading("Archive, C++20 Checksums & QR Generator");
        ui.add_space(12.0);

        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("C++20 File Checksums (SHA-256 & CRC32)").size(17.0).strong());
            if primary_button(ui, "Hash File").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_file() {
                    match compute_file_checksums(&p) {
                        Ok(s) => {
                            self.checksum_output = serde_json::to_string_pretty(&s).unwrap_or_default();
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

        ui.add_space(16.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("ZIP Archive Pack & Extract").size(17.0).strong());
            ui.horizontal(|ui| {
                if primary_button(ui, "Pack to ZIP").clicked() {
                    if let (Some(files), Some(out)) = (
                        rfd::FileDialog::new().pick_files(),
                        rfd::FileDialog::new().set_file_name("archive.zip").add_filter("ZIP", &["zip"]).save_file(),
                    ) {
                        match zip_create(&files, &out) {
                            Ok(_) => self.status = format!("Created ZIP: {}", out.display()),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
                if secondary_button(ui, "Extract ZIP").clicked() {
                    if let (Some(zip_file), Some(dir)) = (
                        rfd::FileDialog::new().add_filter("ZIP", &["zip"]).pick_file(),
                        rfd::FileDialog::new().pick_folder(),
                    ) {
                        match zip_extract(&zip_file, &dir) {
                            Ok(f) => self.status = format!("Extracted {} file(s) to {}", f.len(), dir.display()),
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
            });
        });

        ui.add_space(16.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("QR Code Generator (SVG)").size(17.0).strong());
            ui.text_edit_singleline(&mut self.qr_text);
            if primary_button(ui, "Save QR SVG").clicked() {
                if let Some(out) = rfd::FileDialog::new().set_file_name("qrcode.svg").add_filter("SVG", &["svg"]).save_file() {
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
        ui.heading("C++20 Deep File & EXIF Inspector");
        ui.label(RichText::new("Inspect format, size, bitmap depth, EXIF camera/device/date/GPS, SHA-256, and strip privacy metadata.").weak());
        ui.add_space(12.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                if primary_button(ui, "Inspect File").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        match omni_core::metadata::inspect_deep_file_details(&p) {
                            Ok(info) => {
                                self.inspect_output = serde_json::to_string_pretty(&info).unwrap_or_default();
                                self.status = format!("Inspected {}", p.display());
                            }
                            Err(e) => self.status = format!("Error: {e}"),
                        }
                    }
                }
                if secondary_button(ui, "Strip JPEG EXIF/GPS").clicked() {
                    if let Some(src) = rfd::FileDialog::new().add_filter("JPEG", &["jpg", "jpeg"]).pick_file() {
                        let default_name = default_export_name(Some(&src), "clean", "jpg");
                        if let Some(out) = rfd::FileDialog::new().set_file_name(&default_name).add_filter("JPEG", &["jpg", "jpeg"]).save_file() {
                            match omni_core::metadata::strip_exif_file(&src, &out, true) {
                                Ok(_) => self.status = format!("Stripped EXIF/GPS safely to {}", out.display()),
                                Err(e) => self.status = format!("Error: {e}"),
                            }
                        }
                    }
                }
            });
            if !self.inspect_output.is_empty() {
                ui.add_space(8.0);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    ui.code(&self.inspect_output);
                });
            }
        });
    }

    fn ui_hardware(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Hardware & Environment");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, "Refresh").clicked() {
                    self.hw = collect_hardware_info();
                }
            });
        });
        ui.add_space(12.0);

        let hrs = self.hw.uptime_secs / 3600;
        let mins = (self.hw.uptime_secs % 3600) / 60;
        let secs = self.hw.uptime_secs % 60;

        ui.columns(4, |cols| {
            card_frame(self.settings.theme).show(&mut cols[0], |ui| {
                ui.label(RichText::new(format!("{}C / {}T", self.hw.physical_cores, self.hw.logical_cores)).size(22.0).strong());
                ui.label(RichText::new(format!("CPU ({} MHz)", self.hw.cpu_freq_mhz)).weak());
            });
            card_frame(self.settings.theme).show(&mut cols[1], |ui| {
                ui.label(RichText::new(format!("{:.1} GB", self.hw.total_ram_mb as f64 / 1024.0)).size(22.0).strong());
                ui.label(RichText::new(format!("RAM ({:.1} GB free)", self.hw.available_ram_mb as f64 / 1024.0)).weak());
            });
            card_frame(self.settings.theme).show(&mut cols[2], |ui| {
                ui.label(RichText::new(format!("{:.1} GB", self.hw.total_swap_mb as f64 / 1024.0)).size(22.0).strong());
                ui.label(RichText::new(format!("Pagefile ({:.1} GB used)", self.hw.used_swap_mb as f64 / 1024.0)).weak());
            });
            card_frame(self.settings.theme).show(&mut cols[3], |ui| {
                ui.label(RichText::new(format!("{hrs}h {mins}m {secs}s")).size(22.0).strong());
                ui.label(RichText::new("System Uptime").weak());
            });
        });

        ui.add_space(14.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("System & Processor").size(17.0).strong());
            ui.separator();
            kv_row(ui, "Operating System", &format!("{} {} ({} / {}-bit)", self.hw.os_name, self.hw.os_version, self.hw.architecture, self.hw.pointer_width_bits));
            kv_row(ui, "Processor", &self.hw.cpu_brand);
            kv_row(ui, "Clock Speed", &format!("{} MHz", self.hw.cpu_freq_mhz));
            kv_row(ui, "Cores / Threads", &format!("{} physical / {} logical", self.hw.physical_cores, self.hw.logical_cores));
            for (idx, g) in self.hw.gpu_details.iter().enumerate() {
                kv_row(
                    ui,
                    &format!("GPU #{}", idx + 1),
                    &format!("{} • {} MB VRAM • Driver {}", g.name, g.vram_mb, g.driver_version),
                );
            }
        });

        ui.add_space(14.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("External Tools & Integrations").size(17.0).strong());
            ui.separator();
            tool_status_row(ui, "LibreOffice (soffice)", self.hw.libreoffice_available, &self.hw.libreoffice_path);
            tool_status_row(ui, "FFmpeg", self.hw.ffmpeg_available, &self.hw.ffmpeg_path);
            tool_status_row(ui, "Tesseract OCR", self.hw.tesseract_available, &self.hw.tesseract_path);
        });
    }

    fn ui_process_viewer(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if self.proc_last_sample.elapsed() >= Duration::from_secs(1) {
            self.proc_snap = sample_self_process(&mut self.proc_sys);
            if self.proc_snap.memory_mb > self.proc_peak_ram_mb {
                self.proc_peak_ram_mb = self.proc_snap.memory_mb;
            }
            if self.proc_mem_history.len() >= 60 {
                self.proc_mem_history.pop_front();
            }
            if self.proc_cpu_history.len() >= 60 {
                self.proc_cpu_history.pop_front();
            }
            self.proc_mem_history.push_back(self.proc_snap.memory_mb as f32);
            self.proc_cpu_history.push_back(self.proc_snap.cpu_percent);
            self.proc_last_sample = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(1));

        ui.heading("Process Viewer");
        ui.label(RichText::new("What OmniConvert is using right now. Updated every second while this page is open.").weak());
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("High Performance Mode").strong());
            ui.checkbox(&mut self.high_perf_mode, "Reduce extra UI work on low-end PCs");
        });
        ui.add_space(10.0);

        ui.columns(4, |cols| {
            card_frame(self.settings.theme).show(&mut cols[0], |ui| {
                ui.label(RichText::new(format!("{:.1} MB", self.proc_snap.memory_mb)).size(24.0).strong());
                ui.label(RichText::new("Memory").weak());
            });
            card_frame(self.settings.theme).show(&mut cols[1], |ui| {
                ui.label(RichText::new(format!("{:.1} MB", self.proc_snap.virtual_memory_mb)).size(24.0).strong());
                ui.label(RichText::new("Virtual / Commit").weak());
            });
            card_frame(self.settings.theme).show(&mut cols[2], |ui| {
                ui.label(RichText::new(format!("{:.1}%", self.proc_snap.cpu_percent)).size(24.0).strong());
                ui.label(RichText::new("Processor").weak());
            });
            card_frame(self.settings.theme).show(&mut cols[3], |ui| {
                ui.label(RichText::new(format!("{:.1} MB", self.proc_peak_ram_mb)).size(24.0).strong());
                ui.label(RichText::new("Peak RAM").weak());
            });
        });

        ui.add_space(12.0);
        ui.columns(2, |cols| {
            let max_mem = self.proc_mem_history.iter().copied().fold(64.0_f32, f32::max) * 1.25;
            card_frame(self.settings.theme).show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Memory, last minute").weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{:.0} MB", max_mem)).weak());
                    });
                });
                draw_sparkline(ui, &self.proc_mem_history, max_mem, Color32::from_rgb(59, 130, 246));
            });

            let max_cpu = self.proc_cpu_history.iter().copied().fold(25.0_f32, f32::max) * 1.25;
            card_frame(self.settings.theme).show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Processor, last minute").weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{:.0}%", max_cpu)).weak());
                    });
                });
                draw_sparkline(ui, &self.proc_cpu_history, max_cpu, Color32::from_rgb(34, 197, 94));
            });
        });

        ui.add_space(14.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.label(RichText::new("OmniConvert in detail").size(17.0).strong());
            ui.separator();
            kv_row(ui, "Process Name", &self.proc_snap.name);
            kv_row(ui, "PID", &self.proc_snap.pid.to_string());
            kv_row(ui, "Reserved memory (commit)", &format!("{:.1} MB", self.proc_snap.virtual_memory_mb));
            kv_row(ui, "Most in RAM since started", &format!("{:.1} MB", self.proc_peak_ram_mb));
            kv_row(ui, "Running for", &format!("{} s", self.proc_snap.run_time_secs));
            ui.add_space(8.0);
            if secondary_button(ui, "Free unused memory").clicked() {
                self.preview_texture = None;
                self.preview_text.clear();
                self.svg_preview.clear();
                self.inspect_output.clear();
                self.status = "Released cached preview textures and buffers.".into();
            }
        });
    }

    fn ui_settings(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.heading("Application Settings");
        ui.add_space(12.0);
        card_frame(self.settings.theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Theme:");
                let prev = self.settings.theme;
                egui::ComboBox::from_id_salt("app_theme")
                    .selected_text(format!("{:?}", self.settings.theme))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.theme, AppTheme::Dark, "Dark (Obsidian)");
                        ui.selectable_value(&mut self.settings.theme, AppTheme::Midnight, "Midnight (Navy)");
                        ui.selectable_value(&mut self.settings.theme, AppTheme::Light, "Light (Clean)");
                    });
                if self.settings.theme != prev {
                    configure_style(ctx, self.settings.theme);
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
                if secondary_button(ui, "Browse").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.settings.default_output_dir = dir.display().to_string();
                    }
                }
            });

            ui.add_space(12.0);
            ui.separator();
            ui.label(RichText::new("External Tool Paths (Optional Overrides)").size(17.0).strong());
            ui.label(
                RichText::new(format!(
                    "Saved safely to {}",
                    omni_core::settings::config_file_path().display()
                ))
                .weak(),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label("LibreOffice (soffice):");
                ui.text_edit_singleline(&mut self.settings.libreoffice_path);
                if secondary_button(ui, "Browse").clicked() {
                    if let Some(f) = rfd::FileDialog::new().pick_file() {
                        self.settings.libreoffice_path = f.display().to_string();
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Tesseract OCR:");
                ui.text_edit_singleline(&mut self.settings.tesseract_path);
                if secondary_button(ui, "Browse").clicked() {
                    if let Some(f) = rfd::FileDialog::new().pick_file() {
                        self.settings.tesseract_path = f.display().to_string();
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("FFmpeg:");
                ui.text_edit_singleline(&mut self.settings.ffmpeg_path);
                if secondary_button(ui, "Browse").clicked() {
                    if let Some(f) = rfd::FileDialog::new().pick_file() {
                        self.settings.ffmpeg_path = f.display().to_string();
                    }
                }
            });

            if secondary_button(ui, "Auto-Detect All Tools (C++20)").clicked() {
                if let Some(p) = omni_core::native::find_tool_native("soffice") {
                    self.settings.libreoffice_path = p.display().to_string();
                }
                if let Some(p) = omni_core::native::find_tool_native("tesseract") {
                    self.settings.tesseract_path = p.display().to_string();
                }
                if let Some(p) = omni_core::native::find_tool_native("ffmpeg") {
                    self.settings.ffmpeg_path = p.display().to_string();
                }
                self.hw = collect_hardware_info();
                self.status = "Auto-detected installed tool paths.".into();
            }

            ui.add_space(12.0);
            if primary_button(ui, "Save & Apply").clicked() {
                let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("omni-gui"));
                let res = save_settings(&self.settings)
                    .and_then(|_| apply_autostart(self.settings.autostart, &exe));
                self.hw = collect_hardware_info();
                match res {
                    Ok(_) => self.status = "Settings saved safely to settings.json and OS startup updated.".into(),
                    Err(e) => self.status = format!("Error saving settings: {e}"),
                }
            }
        });
    }
}

fn kv_row(ui: &mut egui::Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).weak());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).strong());
        });
    });
}

fn tool_status_row(ui: &mut egui::Ui, name: &str, available: bool, path: &str) {
    ui.horizontal(|ui| {
        let badge_color = if available {
            Color32::from_rgb(34, 197, 94)
        } else {
            Color32::from_rgb(239, 68, 68)
        };
        let badge = if available { "Available" } else { "Not Found" };
        ui.label(RichText::new(name).strong());
        ui.label(RichText::new(format!("[{badge}]")).color(badge_color).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(path).size(12.5).weak());
        });
    });
}

fn draw_sparkline(ui: &mut egui::Ui, samples: &VecDeque<f32>, max_val: f32, color: Color32) {
    let desired = Vec2::new(ui.available_width(), 90.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), ui.visuals().extreme_bg_color);

    if samples.len() < 2 {
        return;
    }
    let max_v = max_val.max(1.0);
    let count = samples.len();
    let mut pts = Vec::with_capacity(count);
    for (i, &val) in samples.iter().enumerate() {
        let x = rect.left() + (i as f32 / (count - 1).max(1) as f32) * rect.width();
        let norm = (val / max_v).clamp(0.0, 1.0);
        let y = rect.bottom() - norm * (rect.height() - 8.0) - 4.0;
        pts.push(egui::pos2(x, y));
    }

    let fill_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 45);
    for i in 0..pts.len() - 1 {
        let poly = vec![
            pts[i],
            pts[i + 1],
            egui::pos2(pts[i + 1].x, rect.bottom()),
            egui::pos2(pts[i].x, rect.bottom()),
        ];
        painter.add(egui::Shape::convex_polygon(poly, fill_color, Stroke::NONE));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../resources/icons/app_icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([840.0, 540.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "OmniConvert — by SyntX34",
        options,
        Box::new(|cc| Ok(Box::new(OmniGuiApp::new(cc)))),
    )
}
