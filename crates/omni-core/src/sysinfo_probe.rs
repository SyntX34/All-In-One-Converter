use serde::Serialize;
use std::process::Command;
use sysinfo::System;

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub os_name: String,
    pub os_version: String,
    pub architecture: String,
    pub pointer_width_bits: usize,
    pub cpu_brand: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub gpus: Vec<String>,
    pub ffmpeg_available: bool,
    pub libreoffice_available: bool,
}

fn command_exists(program: &str, arg: &str) -> bool {
    Command::new(program)
        .arg(arg)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(target_os = "windows")]
fn detect_gpus() -> Vec<String> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name",
        ])
        .output();

    if let Ok(out) = output {
        if out.status.success() {
            let list: Vec<String> = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(ToOwned::to_owned)
                .collect();
            if !list.is_empty() {
                return list;
            }
        }
    }
    vec!["Unknown GPU".to_string()]
}

#[cfg(target_os = "linux")]
fn detect_gpus() -> Vec<String> {
    if let Ok(out) = Command::new("lspci").output() {
        if out.status.success() {
            let list: Vec<String> = String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter(|l| l.contains("VGA") || l.contains("3D controller"))
                .map(|l| l.split(':').skip(2).collect::<Vec<_>>().join(":").trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            if !list.is_empty() {
                return list;
            }
        }
    }
    vec!["Unknown GPU".to_string()]
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn detect_gpus() -> Vec<String> {
    vec!["Unknown GPU".to_string()]
}

pub fn collect_hardware_info() -> HardwareInfo {
    let mut sys = System::new_all();
    sys.refresh_memory();
    sys.refresh_cpu_all();

    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let physical_cores = sys.physical_core_count().unwrap_or(1);
    let logical_cores = sys.cpus().len().max(1);

    let total_ram_mb = sys.total_memory() / (1024 * 1024);
    let available_ram_mb = sys.available_memory() / (1024 * 1024);

    HardwareInfo {
        os_name: System::name().unwrap_or_else(|| std::env::consts::OS.to_string()),
        os_version: System::os_version().unwrap_or_else(|| "unknown".to_string()),
        architecture: std::env::consts::ARCH.to_string(),
        pointer_width_bits: usize::BITS as usize,
        cpu_brand,
        physical_cores,
        logical_cores,
        total_ram_mb,
        available_ram_mb,
        gpus: detect_gpus(),
        ffmpeg_available: crate::settings::resolve_tool_path("ffmpeg").is_some()
            || command_exists("ffmpeg", "-version"),
        libreoffice_available: crate::settings::resolve_tool_path("soffice").is_some()
            || command_exists("soffice", "--version"),
    }
}
