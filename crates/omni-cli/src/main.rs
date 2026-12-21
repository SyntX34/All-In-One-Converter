use clap::{Parser, Subcommand};
use omni_core::data_tools::{csv_to_json, file_to_data_uri, json_to_csv};
use omni_core::doc_pdf::{docx_to_pdf, text_to_pdf};
use omni_core::image_pdf::{convert_image, images_to_pdf};
use omni_core::image_tools::{
    image_to_ico, image_to_svg_code, transform_image, IcoOptions, ImageTransformOptions,
    ResizeQuality, SvgMode, SvgOptions,
};
use omni_core::media::{video_to_audio, AudioFormat, AudioOptions};
use omni_core::native::{analyze_file, recover_jpeg_bytes};
use omni_core::sysinfo_probe::collect_hardware_info;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "omni-cli",
    version,
    author = "SyntX34",
    about = "OmniConvert - Fast Rust + C++20 all-in-one file converter"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /* Print detected CPU, GPU, RAM, OS, and available external tools. */
    Sysinfo,

    /* Analyze a file with the C++20 native magic-byte & entropy inspector. */
    Inspect {
        input: PathBuf,
    },

    /* Attempt to recover a truncated or trailing-garbage JPEG stream. */
    RecoverJpeg {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert one or more images (JPG, PNG, WebP, BMP, TIFF) into a single PDF. */
    Img2pdf {
        #[arg(short, long)]
        output: PathBuf,
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },

    /* Convert an image between formats (e.g. png -> jpg, webp -> png). */
    ImgConvert {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert an image into a multi-size .ico file with selectable resampling quality. */
    Img2ico {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value = "16,32,48,64,128,256")]
        sizes: String,
        #[arg(short, long, default_value = "high")]
        quality: String,
    },

    /* Convert an image into standalone SVG markup (vector or embed mode). */
    Img2svg {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(short, long, default_value = "vector")]
        mode: String,
        #[arg(long, default_value_t = 96)]
        max_width: u32,
        #[arg(long, default_value_t = 16)]
        color_step: u8,
    },

    /* Resize, rotate, grayscale, or compress an image. */
    ImgTransform {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(short, long, default_value_t = 85)]
        quality: u8,
        #[arg(long, default_value_t = false)]
        grayscale: bool,
        #[arg(long, default_value_t = 0)]
        rotate: u16,
    },

    /* Encode a file into a Base64 Data URI. */
    Base64 {
        input: PathBuf,
    },

    /* Convert a JSON array file to CSV. */
    Json2csv {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert a CSV file to pretty-printed JSON. */
    Csv2json {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Convert a DOCX document to PDF (native parser or LibreOffice fallback). */
    Docx2pdf {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = true)]
        libreoffice: bool,
    },

    /* Convert a plain text or Markdown file to PDF. */
    Txt2pdf {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },

    /* Extract audio from a video file with format, bitrate, and encoder control. */
    Vid2aud {
        #[arg(short, long)]
        input: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(short, long, default_value = "mp3")]
        format: String,
        #[arg(short, long)]
        bitrate: Option<String>,
        #[arg(long)]
        sample_rate: Option<u32>,
        #[arg(long)]
        channels: Option<u8>,
        #[arg(short, long)]
        encoder: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Sysinfo => {
            let info = collect_hardware_info();
            println!(
                "{}",
                serde_json::to_string_pretty(&info).unwrap_or_default()
            );
            Ok(())
        }
        Commands::Inspect { input } => analyze_file(&input).map(|info| {
            println!(
                "{}",
                serde_json::to_string_pretty(&info).unwrap_or_default()
            );
        }),
        Commands::RecoverJpeg { input, output } => {
            std::fs::read(&input)
                .map_err(omni_core::OmniError::Io)
                .and_then(|bytes| recover_jpeg_bytes(&bytes))
                .and_then(|fixed| {
                    std::fs::write(&output, fixed)?;
                    println!("Recovered JPEG saved to {}", output.display());
                    Ok(())
                })
        }
        Commands::Img2pdf { output, inputs } => images_to_pdf(&inputs, &output).map(|_| {
            println!("Created PDF: {}", output.display());
        }),
        Commands::ImgConvert { input, output } => convert_image(&input, &output).map(|_| {
            println!("Converted image: {}", output.display());
        }),
        Commands::Img2ico {
            input,
            output,
            sizes,
            quality,
        } => {
            let parsed_sizes: Vec<u32> = sizes
                .split(',')
                .filter_map(|s| s.trim().parse::<u32>().ok())
                .collect();
            let opts = IcoOptions {
                sizes: parsed_sizes,
                quality: ResizeQuality::from_str_loose(&quality),
            };
            image_to_ico(&input, &output, &opts).map(|_| {
                println!("Created ICO: {}", output.display());
            })
        }
        Commands::Img2svg {
            input,
            output,
            mode,
            max_width,
            color_step,
        } => {
            let svg_mode = if mode.eq_ignore_ascii_case("embed") {
                SvgMode::Embed
            } else {
                SvgMode::Vector
            };
            let opts = SvgOptions {
                mode: svg_mode,
                max_width,
                color_step,
            };
            image_to_svg_code(&input, &opts).and_then(|svg| {
                if let Some(out_path) = output {
                    std::fs::write(&out_path, svg)?;
                    println!("Saved SVG: {}", out_path.display());
                } else {
                    println!("{svg}");
                }
                Ok(())
            })
        }
        Commands::ImgTransform {
            input,
            output,
            width,
            height,
            quality,
            grayscale,
            rotate,
        } => {
            let opts = ImageTransformOptions {
                width,
                height,
                quality,
                grayscale,
                rotate_deg: rotate,
            };
            transform_image(&input, &output, &opts).map(|_| {
                println!("Saved transformed image: {}", output.display());
            })
        }
        Commands::Base64 { input } => file_to_data_uri(&input).map(|uri| {
            println!("{uri}");
        }),
        Commands::Json2csv { input, output } => std::fs::read_to_string(&input)
            .map_err(omni_core::OmniError::Io)
            .and_then(|s| json_to_csv(&s))
            .and_then(|csv| {
                std::fs::write(&output, csv)?;
                println!("Saved CSV: {}", output.display());
                Ok(())
            }),
        Commands::Csv2json { input, output } => std::fs::read_to_string(&input)
            .map_err(omni_core::OmniError::Io)
            .and_then(|s| csv_to_json(&s))
            .and_then(|json| {
                std::fs::write(&output, json)?;
                println!("Saved JSON: {}", output.display());
                Ok(())
            }),
        Commands::Docx2pdf {
            input,
            output,
            libreoffice,
        } => docx_to_pdf(&input, &output, libreoffice).map(|_| {
            println!("Created PDF: {}", output.display());
        }),
        Commands::Txt2pdf { input, output } => text_to_pdf(&input, &output).map(|_| {
            println!("Created PDF: {}", output.display());
        }),
        Commands::Vid2aud {
            input,
            output,
            format,
            bitrate,
            sample_rate,
            channels,
            encoder,
        } => AudioFormat::from_str_loose(&format).and_then(|fmt| {
            let opts = AudioOptions {
                format: fmt,
                bitrate: bitrate.or_else(|| Some("192k".to_string())),
                sample_rate,
                channels,
                encoder,
            };
            video_to_audio(&input, &output, &opts).map(|final_path| {
                println!("Extracted audio: {}", final_path.display());
            })
        }),
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}
