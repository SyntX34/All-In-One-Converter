use crate::{OmniError, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    Mp3,
    Aac,
    M4a,
    Flac,
    Wav,
    Ogg,
    Opus,
}

impl AudioFormat {
    pub fn from_str_loose(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mp3" => Ok(Self::Mp3),
            "aac" => Ok(Self::Aac),
            "m4a" => Ok(Self::M4a),
            "flac" => Ok(Self::Flac),
            "wav" => Ok(Self::Wav),
            "ogg" => Ok(Self::Ogg),
            "opus" => Ok(Self::Opus),
            other => Err(OmniError::InvalidInput(format!(
                "Unsupported audio format: {other}"
            ))),
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Aac => "aac",
            Self::M4a => "m4a",
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
        }
    }

    pub fn default_encoder(self) -> &'static str {
        match self {
            Self::Mp3 => "libmp3lame",
            Self::Aac | Self::M4a => "aac",
            Self::Flac => "flac",
            Self::Wav => "pcm_s16le",
            Self::Ogg => "libvorbis",
            Self::Opus => "libopus",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioOptions {
    pub format: AudioFormat,
    pub bitrate: Option<String>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub encoder: Option<String>,
}

impl Default for AudioOptions {
    fn default() -> Self {
        Self {
            format: AudioFormat::Mp3,
            bitrate: Some("192k".to_string()),
            sample_rate: Some(44100),
            channels: Some(2),
            encoder: None,
        }
    }
}

/* Ensures the output path ends with the selected audio format extension. */
pub fn normalize_audio_output_path(output: &Path, format: AudioFormat) -> PathBuf {
    let expected = format.extension();
    let matches = output
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case(expected))
        .unwrap_or(false);

    if matches {
        output.to_path_buf()
    } else {
        output.with_extension(expected)
    }
}

pub fn video_to_audio(input: &Path, output: &Path, opts: &AudioOptions) -> Result<PathBuf> {
    let final_output = normalize_audio_output_path(output, opts.format);
    let encoder = opts
        .encoder
        .as_deref()
        .unwrap_or_else(|| opts.format.default_encoder());

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-i"])
        .arg(input)
        .args(["-vn", "-c:a", encoder]);

    if let Some(ref br) = opts.bitrate {
        if !matches!(opts.format, AudioFormat::Flac | AudioFormat::Wav) {
            cmd.args(["-b:a", br]);
        }
    }
    if let Some(sr) = opts.sample_rate {
        cmd.args(["-ar", &sr.to_string()]);
    }
    if let Some(ch) = opts.channels {
        cmd.args(["-ac", &ch.to_string()]);
    }

    cmd.arg(&final_output);

    let result = cmd.output().map_err(|e| {
        OmniError::ExternalTool(format!("Failed to invoke ffmpeg (is it installed?): {e}"))
    })?;

    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(OmniError::ExternalTool(format!(
            "ffmpeg exited with error: {stderr}"
        )));
    }

    Ok(final_output)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoOptions {
    pub encoder: String,
    pub crf: u8,
    pub scale_width: Option<u32>,
}

impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            encoder: "auto".to_string(),
            crf: 23,
            scale_width: None,
        }
    }
}

/* Picks a hardware H.264 encoder when available, falling back to libx264. */
pub fn detect_video_encoder() -> &'static str {
    let hw = crate::sysinfo_probe::collect_hardware_info();
    let joined = hw.gpus.join(" ").to_ascii_lowercase();
    if joined.contains("nvidia") {
        "h264_nvenc"
    } else if joined.contains("amd") || joined.contains("radeon") {
        "h264_amf"
    } else if joined.contains("intel") {
        "h264_qsv"
    } else {
        "libx264"
    }
}

/* Converts or compresses a video file using FFmpeg with optional GPU acceleration. */
pub fn video_to_video(input: &Path, output: &Path, opts: &VideoOptions) -> Result<()> {
    let enc = if opts.encoder.trim().is_empty() || opts.encoder.eq_ignore_ascii_case("auto") {
        detect_video_encoder()
    } else {
        opts.encoder.as_str()
    };

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-i"]).arg(input).args(["-c:v", enc]);

    if enc == "libx264" || enc == "libx265" {
        cmd.args(["-crf", &opts.crf.clamp(14, 40).to_string()]);
    }
    if let Some(w) = opts.scale_width {
        cmd.args(["-vf", &format!("scale={w}:-2")]);
    }

    cmd.args(["-c:a", "aac", "-b:a", "192k"]).arg(output);

    let result = cmd.output().map_err(|e| {
        OmniError::ExternalTool(format!("Failed to invoke ffmpeg: {e}"))
    })?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(OmniError::ExternalTool(format!("ffmpeg error: {stderr}")));
    }
    Ok(())
}

/* Converts a video clip into a high-quality palette-optimized animated GIF. */
pub fn video_to_gif(input: &Path, output: &Path, fps: u32, width: u32) -> Result<()> {
    let vf = format!(
        "fps={},scale={}:-1:flags=lanczos,split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse",
        fps.clamp(5, 30),
        width.clamp(120, 1280)
    );
    let result = Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(input)
        .args(["-vf", &vf, "-loop", "0"])
        .arg(output)
        .output()
        .map_err(|e| OmniError::ExternalTool(format!("Failed to invoke ffmpeg: {e}")))?;

    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(OmniError::ExternalTool(format!("ffmpeg GIF error: {stderr}")));
    }
    Ok(())
}

/* Converts between audio formats (MP3, WAV, FLAC, OGG, OPUS, AAC, M4A). */
pub fn audio_convert(input: &Path, output: &Path, opts: &AudioOptions) -> Result<PathBuf> {
    video_to_audio(input, output, opts)
}
