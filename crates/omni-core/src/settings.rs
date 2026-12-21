use crate::{OmniError, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppTheme {
    Dark,
    Light,
    Midnight,
}

impl Default for AppTheme {
    fn default() -> Self {
        Self::Dark
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: AppTheme,
    pub autostart: bool,
    pub start_minimized: bool,
    pub default_output_dir: String,
    pub default_pdf_page_size: String,
    pub default_audio_format: String,
    pub default_audio_bitrate: String,
    pub web_port: u16,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: AppTheme::Dark,
            autostart: false,
            start_minimized: false,
            default_output_dir: String::new(),
            default_pdf_page_size: "auto".to_string(),
            default_audio_format: "mp3".to_string(),
            default_audio_bitrate: "192k".to_string(),
            web_port: 8080,
        }
    }
}

pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("OmniConvert");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("OmniConvert");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join("OmniConvert");
        }
    }
    PathBuf::from(".omniconvert")
}

pub fn config_file_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_settings() -> AppSettings {
    let path = config_file_path();
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
            return parsed;
        }
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) -> Result<()> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| OmniError::InvalidInput(format!("Failed to serialize settings: {e}")))?;
    std::fs::write(config_file_path(), json)?;
    Ok(())
}

/* Configures OS-level autostart for Windows (HKCU Run) or Linux (XDG .desktop). */
pub fn apply_autostart(enabled: bool, exe_path: &Path) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            let val = format!("\"{}\"", exe_path.display());
            let status = Command::new("reg")
                .args(["add", key, "/v", "OmniConvert", "/t", "REG_SZ", "/d", &val, "/f"])
                .status()?;
            if !status.success() {
                return Err(OmniError::ExternalTool(
                    "Failed to register Windows startup entry".into(),
                ));
            }
        } else {
            let _ = Command::new("reg")
                .args(["delete", key, "/v", "OmniConvert", "/f"])
                .status();
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME")
            .map_err(|_| OmniError::InvalidInput("HOME environment variable not set".into()))?;
        let autostart_dir = PathBuf::from(home).join(".config").join("autostart");
        let desktop_file = autostart_dir.join("omniconvert.desktop");
        if enabled {
            std::fs::create_dir_all(&autostart_dir)?;
            let content = format!(
                "[Desktop Entry]\n\
                 Type=Application\n\
                 Name=OmniConvert\n\
                 Comment=All-in-One File Converter by SyntX34\n\
                 Exec=\"{}\"\n\
                 Terminal=false\n\
                 X-GNOME-Autostart-enabled=true\n",
                exe_path.display()
            );
            std::fs::write(desktop_file, content)?;
        } else if desktop_file.exists() {
            std::fs::remove_file(desktop_file)?;
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (enabled, exe_path);
        Ok(())
    }
}
