use crate::storage::{PortableRoot, StorageInfo};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(target_os = "linux")]
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Cpu {
    pub vendor: String,
    pub model: String,
    pub cores: usize,
    pub threads: usize,
    pub features: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Gpu {
    pub vendor: String,
    pub model: String,
    pub vram_bytes: Option<u64>,
    pub driver: Option<String>,
    pub backends: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Memory {
    pub total_bytes: u64,
    pub available_bytes: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub schema_version: u32,
    pub os: String,
    pub architecture: String,
    pub cpu: Cpu,
    pub memory: Memory,
    pub gpus: Vec<Gpu>,
    pub storage: StorageInfo,
    pub fingerprint: String,
    pub tier: String,
    pub detection_notes: Vec<String>,
}

pub fn scan(root: &PortableRoot) -> HardwareProfile {
    let mut cpu = Cpu::default();
    let mut memory = Memory::default();
    let mut gpus = Vec::new();
    let mut notes = Vec::new();
    cpu.threads = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1);
    cpu.cores = cpu.threads;
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = fs::read_to_string("/proc/cpuinfo") {
            let field = |key: &str| {
                s.lines()
                    .find_map(|l| {
                        l.split_once(':')
                            .filter(|(k, _)| k.trim() == key)
                            .map(|(_, v)| v.trim().to_string())
                    })
                    .unwrap_or_default()
            };
            cpu.vendor = field("vendor_id");
            cpu.model = field("model name");
            cpu.features = field("flags")
                .split_whitespace()
                .map(str::to_owned)
                .collect();
            let cores = field("cpu cores").parse::<usize>().unwrap_or(cpu.threads);
            cpu.cores = cores.min(cpu.threads);
        }
        if let Ok(s) = fs::read_to_string("/proc/meminfo") {
            let field = |key: &str| {
                s.lines()
                    .find_map(|l| {
                        l.strip_prefix(key)
                            .and_then(|v| v.split_whitespace().next())
                            .and_then(|v| v.parse::<u64>().ok())
                    })
                    .unwrap_or(0)
                    * 1024
            };
            memory.total_bytes = field("MemTotal:");
            memory.available_bytes = field("MemAvailable:");
        }
        if let Ok(entries) = fs::read_dir("/sys/class/drm") {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !name
                    .strip_prefix("card")
                    .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
                {
                    continue;
                }
                let p = e.path().join("device");
                let vendor = fs::read_to_string(p.join("vendor")).unwrap_or_default();
                let vendor = match vendor.trim() {
                    "0x10de" => "nvidia",
                    "0x1002" => "amd",
                    "0x8086" => "intel",
                    _ => "unknown",
                };
                let model = fs::read_to_string(p.join("device"))
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let vram = fs::read_to_string(p.join("mem_info_vram_total"))
                    .ok()
                    .and_then(|v| v.trim().parse().ok());
                gpus.push(Gpu {
                    vendor: vendor.into(),
                    model,
                    vram_bytes: vram,
                    ..Default::default()
                });
            }
        }
    }
    #[cfg(windows)]
    {
        let script="$c=Get-CimInstance Win32_Processor | Select-Object -First 1; $o=Get-CimInstance Win32_OperatingSystem; @{name=$c.Name;vendor=$c.Manufacturer;cores=$c.NumberOfCores;total=[int64]$o.TotalVisibleMemorySize*1024;available=[int64]$o.FreePhysicalMemory*1024} | ConvertTo-Json";
        if let Ok(o) = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
        {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&o.stdout) {
                cpu.model = v["name"].as_str().unwrap_or("").into();
                cpu.vendor = v["vendor"].as_str().unwrap_or("").into();
                cpu.cores = v["cores"].as_u64().unwrap_or(1) as usize;
                memory.total_bytes = v["total"].as_u64().unwrap_or(0);
                memory.available_bytes = v["available"].as_u64().unwrap_or(0);
            }
        }
        if let Ok(o)=Command::new("powershell").args(["-NoProfile","-NonInteractive","-Command","@(Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion) | ConvertTo-Json"]).output() {
            if let Ok(v)=serde_json::from_slice::<serde_json::Value>(&o.stdout) { let items=if let Some(a)=v.as_array(){a.clone()}else{vec![v]};for x in items {let name=x["Name"].as_str().unwrap_or("");let l=name.to_lowercase();gpus.push(Gpu{vendor:if l.contains("nvidia"){"nvidia"}else if l.contains("amd")||l.contains("radeon"){"amd"}else if l.contains("intel"){"intel"}else{"unknown"}.into(),model:name.into(),driver:x["DriverVersion"].as_str().map(str::to_owned),..Default::default()});} }
        }
    }
    if let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .output()
    {
        if out.status.success() {
            gpus.retain(|g| g.vendor != "nvidia");
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let v: Vec<_> = line.split(',').map(str::trim).collect();
                if v.len() >= 3 {
                    gpus.push(Gpu {
                        vendor: "nvidia".into(),
                        model: v[0].into(),
                        vram_bytes: v[1].parse::<u64>().ok().map(|n| n * 1024 * 1024),
                        driver: Some(v[2].into()),
                        backends: vec!["cuda".into()],
                    });
                }
            }
        }
    }
    if memory.total_bytes == 0 {
        notes.push("Memory detection unavailable".into());
    }
    notes.push("GPU backend availability must also be verified by the installed runtime".into());
    let fingerprint = format!(
        "{:x}",
        Sha256::digest(format!(
            "{}:{}:{}:{}:{}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            cpu.model,
            memory.total_bytes,
            gpus.iter()
                .map(|g| g.model.as_str())
                .collect::<Vec<_>>()
                .join("|")
        ))
    );
    let tier = if gpus
        .iter()
        .any(|g| g.vram_bytes.unwrap_or(0) >= 8 * 1024 * 1024 * 1024)
    {
        "A"
    } else if !gpus.is_empty() {
        "B"
    } else if memory.total_bytes >= 16 * 1024 * 1024 * 1024 {
        "C"
    } else {
        "D"
    };
    HardwareProfile {
        schema_version: 1,
        os: std::env::consts::OS.into(),
        architecture: std::env::consts::ARCH.into(),
        cpu,
        memory,
        gpus,
        storage: root.info(),
        fingerprint,
        tier: tier.into(),
        detection_notes: notes,
    }
}
