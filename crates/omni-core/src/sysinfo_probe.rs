use serde::Serialize;
use std::process::Command;
use sysinfo::{Pid, ProcessesToUpdate, System};

#[derive(Debug, Clone, Serialize)]
pub struct GpuDevice {
    pub name: String,
    pub vram_mb: u64,
    pub driver_version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub os_name: String,
    pub os_version: String,
    pub architecture: String,
    pub pointer_width_bits: usize,
    pub uptime_secs: u64,
    pub cpu_brand: String,
    pub cpu_freq_mhz: u64,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub total_ram_mb: u64,
    pub available_ram_mb: u64,
    pub total_swap_mb: u64,
    pub used_swap_mb: u64,
    pub gpus: Vec<String>,
    pub gpu_details: Vec<GpuDevice>,
    pub ffmpeg_available: bool,
    pub ffmpeg_path: String,
    pub libreoffice_available: bool,
    pub libreoffice_path: String,
    pub tesseract_available: bool,
    pub tesseract_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessSnapshot {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_mb: f64,
    pub virtual_memory_mb: f64,
    pub run_time_secs: u64,
}

fn command_exists(program: &str, arg: &str) -> bool {
    Command::new(program)
        .arg(arg)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(target_os = "windows")]
fn detect_gpu_details() -> Vec<GpuDevice> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_VideoController | ForEach-Object { \"$($_.Name)|$($_.AdapterRAM)|$($_.DriverVersion)\" }",
        ])
        .output();

    if let Ok(out) = output {
        if out.status.success() {
            let mut list = Vec::new();
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let parts: Vec<&str> = line.split('|').collect();
                if parts.len() >= 3 && !parts[0].trim().is_empty() {
                    let vram_bytes: u64 = parts[1].trim().parse().unwrap_or(0);
                    list.push(GpuDevice {
                        name: parts[0].trim().to_string(),
                        vram_mb: vram_bytes / (1024 * 1024),
                        driver_version: parts[2].trim().to_string(),
                    });
                }
            }
            if !list.is_empty() {
                return list;
            }
        }
    }
    vec![GpuDevice {
        name: "Unknown GPU".to_string(),
        vram_mb: 0,
        driver_version: "N/A".to_string(),
    }]
}

#[cfg(target_os = "linux")]
fn detect_gpu_details() -> Vec<GpuDevice> {
    if let Ok(out) = Command::new("lspci").output() {
        if out.status.success() {
            let list: Vec<GpuDevice> = String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter(|l| l.contains("VGA") || l.contains("3D controller"))
                .map(|l| GpuDevice {
                    name: l.split(':').skip(2).collect::<Vec<_>>().join(":").trim().to_string(),
                    vram_mb: 0,
                    driver_version: "Linux Kernel".to_string(),
                })
                .filter(|g| !g.name.is_empty())
                .collect();
            if !list.is_empty() {
                return list;
            }
        }
    }
    vec![GpuDevice {
        name: "Unknown GPU".to_string(),
        vram_mb: 0,
        driver_version: "N/A".to_string(),
    }]
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn detect_gpu_details() -> Vec<GpuDevice> {
    vec![GpuDevice {
        name: "Unknown GPU".to_string(),
        vram_mb: 0,
        driver_version: "N/A".to_string(),
    }]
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
    let cpu_freq_mhz = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0);

    let physical_cores = sys.physical_core_count().unwrap_or(1);
    let logical_cores = sys.cpus().len().max(1);

    let total_ram_mb = sys.total_memory() / (1024 * 1024);
    let available_ram_mb = sys.available_memory() / (1024 * 1024);
    let total_swap_mb = sys.total_swap() / (1024 * 1024);
    let used_swap_mb = sys.used_swap() / (1024 * 1024);

    let gpu_details = detect_gpu_details();
    let gpus = gpu_details.iter().map(|g| g.name.clone()).collect();

    let ff_path = crate::settings::resolve_tool_path("ffmpeg");
    let lo_path = crate::settings::resolve_tool_path("soffice");
    let ts_path = crate::settings::resolve_tool_path("tesseract");

    HardwareInfo {
        os_name: System::name().unwrap_or_else(|| std::env::consts::OS.to_string()),
        os_version: System::os_version().unwrap_or_else(|| "unknown".to_string()),
        architecture: std::env::consts::ARCH.to_string(),
        pointer_width_bits: usize::BITS as usize,
        uptime_secs: System::uptime(),
        cpu_brand,
        cpu_freq_mhz,
        physical_cores,
        logical_cores,
        total_ram_mb,
        available_ram_mb,
        total_swap_mb,
        used_swap_mb,
        gpus,
        gpu_details,
        ffmpeg_available: ff_path.is_some() || command_exists("ffmpeg", "-version"),
        ffmpeg_path: ff_path.map(|p| p.display().to_string()).unwrap_or_else(|| "Not found".into()),
        libreoffice_available: lo_path.is_some() || command_exists("soffice", "--version"),
        libreoffice_path: lo_path.map(|p| p.display().to_string()).unwrap_or_else(|| "Not found".into()),
        tesseract_available: ts_path.is_some() || command_exists("tesseract", "--version"),
        tesseract_path: ts_path.map(|p| p.display().to_string()).unwrap_or_else(|| "Not found (Windows OCR fallback active)".into()),
    }
}

/* Samples OmniConvert's own live process CPU, RAM, virtual commit, and uptime. */
pub fn sample_self_process(sys: &mut System) -> ProcessSnapshot {
    let pid_u32 = std::process::id();
    let pid = Pid::from_u32(pid_u32);
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);

    if let Some(proc_info) = sys.process(pid) {
        ProcessSnapshot {
            pid: pid_u32,
            name: "OmniConvert".to_string(),
            cpu_percent: proc_info.cpu_usage(),
            memory_mb: proc_info.memory() as f64 / (1024.0 * 1024.0),
            virtual_memory_mb: proc_info.virtual_memory() as f64 / (1024.0 * 1024.0),
            run_time_secs: proc_info.run_time(),
        }
    } else {
        ProcessSnapshot {
            pid: pid_u32,
            name: "OmniConvert".to_string(),
            cpu_percent: 0.0,
            memory_mb: 0.0,
            virtual_memory_mb: 0.0,
            run_time_secs: 0,
        }
    }
}
