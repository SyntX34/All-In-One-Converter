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

    let ffmpeg_bin = crate::settings::resolve_tool_path("ffmpeg")
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let mut cmd = Command::new(ffmpeg_bin);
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
            encoder: "cpu".to_string(),
            crf: 23,
            scale_width: None,
        }
    }
}

/* Detects an optional hardware H.264 encoder, returning None when no supported GPU is present. */
pub fn detect_optional_gpu_encoder() -> Option<&'static str> {
    let hw = crate::sysinfo_probe::collect_hardware_info();
    let joined = hw.gpus.join(" ").to_ascii_lowercase();
    if joined.contains("nvidia") {
        Some("h264_nvenc")
    } else if joined.contains("amd") || joined.contains("radeon") {
        Some("h264_amf")
    } else if joined.contains("intel") {
        Some("h264_qsv")
    } else {
        None
    }
}

fn run_ffmpeg_video(input: &Path, output: &Path, encoder: &str, opts: &VideoOptions) -> Result<()> {
    /* Cap CPU threads to avoid saturating the user's machine on low-end systems. */
    let hw = crate::sysinfo_probe::collect_hardware_info();
    let safe_threads = (hw.logical_cores.saturating_sub(1)).max(1);

    let ffmpeg_bin = crate::settings::resolve_tool_path("ffmpeg")
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(["-y", "-i"])
        .arg(input)
        .args(["-c:v", encoder, "-threads", &safe_threads.to_string()]);

    if encoder == "libx264" || encoder == "libx265" {
        cmd.args(["-preset", "medium", "-crf", &opts.crf.clamp(14, 40).to_string()]);
    }
    if let Some(w) = opts.scale_width {
        cmd.args(["-vf", &format!("scale={w}:-2")]);
    }

    cmd.args(["-c:a", "aac", "-b:a", "192k"]).arg(output);

    let result = cmd
        .output()
        .map_err(|e| OmniError::ExternalTool(format!("Failed to invoke ffmpeg: {e}")))?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        return Err(OmniError::ExternalTool(format!("ffmpeg error: {stderr}")));
    }
    Ok(())
}

/* Converts or compresses video safely: CPU-first (libx264) with automatic fallback if GPU fails. */
pub fn video_to_video(input: &Path, output: &Path, opts: &VideoOptions) -> Result<()> {
    let req = opts.encoder.trim().to_ascii_lowercase();
    let chosen: &str = match req.as_str() {
        "" | "cpu" | "auto" | "libx264" => "libx264",
        "gpu" => detect_optional_gpu_encoder().unwrap_or("libx264"),
        _ => opts.encoder.as_str(),
    };

    match run_ffmpeg_video(input, output, chosen, opts) {
        Ok(()) => Ok(()),
        Err(_) if chosen != "libx264" => {
            /* Graceful fallback to stable CPU software encoding if GPU encoder fails. */
            run_ffmpeg_video(input, output, "libx264", opts)
        }
        Err(e) => Err(e),
    }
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

/* Lists all video, audio, and subtitle streams inside an MKV/MP4/WebM container via ffprobe. */
pub fn probe_media_tracks(input: &Path) -> Result<String> {
    let ffprobe_bin = crate::settings::resolve_tool_path("ffprobe")
        .or_else(|| {
            crate::settings::resolve_tool_path("ffmpeg")
                .and_then(|p| p.parent().map(|d| d.join(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" })))
                .filter(|p| p.exists())
        })
        .unwrap_or_else(|| PathBuf::from("ffprobe"));

    let out = Command::new(ffprobe_bin)
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_streams",
            "-show_format",
        ])
        .arg(input)
        .output()
        .map_err(|e| OmniError::ExternalTool(format!("Failed to invoke ffprobe: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(OmniError::ExternalTool(format!("ffprobe error: {stderr}")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/* Extracts a specific embedded subtitle track (0-based subtitle index) to .srt, .ass, or .vtt. */
pub fn extract_subtitle_track(input: &Path, output: &Path, track_index: usize) -> Result<()> {
    let ffmpeg_bin = crate::settings::resolve_tool_path("ffmpeg")
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let map = format!("0:s:{track_index}");

    let out = Command::new(ffmpeg_bin)
        .args(["-y", "-i"])
        .arg(input)
        .args(["-map", &map])
        .arg(output)
        .output()
        .map_err(|e| OmniError::ExternalTool(format!("Failed to invoke ffmpeg: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(OmniError::ExternalTool(format!(
            "Subtitle extraction failed (track {track_index}): {stderr}"
        )));
    }
    Ok(())
}

/* Extracts a specific audio track (0-based audio index) losslessly without re-encoding. */
pub fn extract_audio_track(input: &Path, output: &Path, track_index: usize) -> Result<()> {
    let ffmpeg_bin = crate::settings::resolve_tool_path("ffmpeg")
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let map = format!("0:a:{track_index}");

    let out = Command::new(ffmpeg_bin)
        .args(["-y", "-i"])
        .arg(input)
        .args(["-map", &map, "-vn", "-c:a", "copy"])
        .arg(output)
        .output()
        .map_err(|e| OmniError::ExternalTool(format!("Failed to invoke ffmpeg: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(OmniError::ExternalTool(format!(
            "Audio track extraction failed (track {track_index}): {stderr}"
        )));
    }
    Ok(())
}

/* Losslessly muxes a video with multiple external audio tracks and subtitle tracks into MKV/MP4. */
pub fn mux_video_tracks(
    video: &Path,
    audio_tracks: &[PathBuf],
    subtitle_tracks: &[PathBuf],
    keep_original_audio: bool,
    output: &Path,
) -> Result<()> {
    let ffmpeg_bin = crate::settings::resolve_tool_path("ffmpeg")
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));

    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args(["-y", "-i"]).arg(video);

    for aud in audio_tracks {
        cmd.arg("-i").arg(aud);
    }
    for sub in subtitle_tracks {
        cmd.arg("-i").arg(sub);
    }

    cmd.args(["-map", "0:v"]);
    if keep_original_audio {
        cmd.args(["-map", "0:a?"]);
    }
    cmd.args(["-map", "0:s?"]);

    let mut input_idx = 1usize;
    for _ in audio_tracks {
        cmd.args(["-map", &format!("{input_idx}:a")]);
        input_idx += 1;
    }
    for _ in subtitle_tracks {
        cmd.args(["-map", &format!("{input_idx}:s")]);
        input_idx += 1;
    }

    cmd.args(["-c", "copy"]).arg(output);

    let out = cmd
        .output()
        .map_err(|e| OmniError::ExternalTool(format!("Failed to invoke ffmpeg: {e}")))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(OmniError::ExternalTool(format!("Muxing failed: {stderr}")));
    }
    Ok(())
}
