use clap::{Parser, Subcommand};
use omni_core::doc_pdf::{docx_to_pdf, text_to_pdf};
use omni_core::image_pdf::{convert_image, images_to_pdf};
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
