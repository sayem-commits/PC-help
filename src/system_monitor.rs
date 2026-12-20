use std::collections::VecDeque;
use std::time::{Duration, Instant};
use sysinfo::{Components, DiskKind, Disks, Networks, System};

const HISTORY_LEN: usize = 60;

#[derive(Clone)]
pub struct CoreInfo {
    pub name: String,
    pub usage: f32,
    pub frequency_mhz: u64,
}

#[derive(Clone)]
pub struct TempSensor {
    pub label: String,
    pub temp_c: f32,
    pub max_c: f32,
    pub critical_c: Option<f32>,
}

#[derive(Clone)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub fs_type: String,
    pub kind: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub removable: bool,
}

#[derive(Clone)]
pub struct NetInfo {
    pub interface: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub total_rx: u64,
    pub total_tx: u64,
}

#[derive(Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory_bytes: u64,
}

#[derive(Clone)]
pub struct RomFirmwareInfo {
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub board_vendor: String,
    pub board_name: String,
    pub firmware_mode: String,
}

pub struct SystemSnapshot {
    pub host_name: String,
    pub os_name: String,
    pub os_version: String,
    pub kernel_version: String,
    pub arch: String,
    pub uptime_secs: u64,

    pub cpu_brand: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub global_cpu_usage: f32,
    pub cpu_history: VecDeque<f32>,
    pub cores: Vec<CoreInfo>,

    pub temps: Vec<TempSensor>,
    pub cpu_temp_c: Option<f32>,

    pub total_ram: u64,
    pub used_ram: u64,
    pub available_ram: u64,
    pub total_swap: u64,
    pub used_swap: u64,
    pub ram_history: VecDeque<f32>,

    pub disks: Vec<DiskInfo>,
    pub networks: Vec<NetInfo>,
    pub processes: Vec<ProcessInfo>,
    pub rom_info: RomFirmwareInfo,
}

pub struct SystemMonitor {
    sys: System,
    disks: Disks,
    components: Components,
    networks: Networks,
    last_refresh: Instant,
    pub snapshot: SystemSnapshot,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let disks = Disks::new_with_refreshed_list();
        let components = Components::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();

        let rom_info = read_rom_firmware_info();

        let mut monitor = Self {
            sys,
            disks,
            components,
            networks,
            last_refresh: Instant::now() - Duration::from_secs(10),
            snapshot: SystemSnapshot {
                host_name: System::host_name().unwrap_or_else(|| "Unknown".into()),
                os_name: System::name().unwrap_or_else(|| std::env::consts::OS.into()),
                os_version: System::long_os_version().unwrap_or_else(|| "Unknown".into()),
                kernel_version: System::kernel_version().unwrap_or_else(|| "Unknown".into()),
                arch: std::env::consts::ARCH.to_string(),
                uptime_secs: System::uptime(),
                cpu_brand: String::new(),
                physical_cores: System::physical_core_count().unwrap_or(0),
                logical_cores: 0,
                global_cpu_usage: 0.0,
                cpu_history: VecDeque::from(vec![0.0; HISTORY_LEN]),
                cores: Vec::new(),
                temps: Vec::new(),
                cpu_temp_c: None,
                total_ram: 0,
                used_ram: 0,
                available_ram: 0,
                total_swap: 0,
                used_swap: 0,
                ram_history: VecDeque::from(vec![0.0; HISTORY_LEN]),
                disks: Vec::new(),
                networks: Vec::new(),
                processes: Vec::new(),
                rom_info,
            },
        };

        monitor.refresh(Duration::from_millis(500));
        monitor
    }

    pub fn refresh(&mut self, interval: Duration) {
        let elapsed = self.last_refresh.elapsed();
        if elapsed < interval {
            return;
        }
        let secs = elapsed.as_secs_f64().max(0.1);
        self.last_refresh = Instant::now();

        self.sys.refresh_cpu();
        self.sys.refresh_memory();
        self.sys.refresh_processes();
        self.disks.refresh();
        self.components.refresh();
        self.networks.refresh();

        self.snapshot.uptime_secs = System::uptime();
        self.snapshot.global_cpu_usage = self.sys.global_cpu_info().cpu_usage();
        self.snapshot.cpu_brand = self
            .sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown Processor".to_string());
        self.snapshot.logical_cores = self.sys.cpus().len();

        push_history(&mut self.snapshot.cpu_history, self.snapshot.global_cpu_usage);

        self.snapshot.cores = self
            .sys
            .cpus()
            .iter()
            .enumerate()
            .map(|(i, cpu)| CoreInfo {
                name: format!("Core {}", i + 1),
                usage: cpu.cpu_usage(),
                frequency_mhz: cpu.frequency(),
            })
            .collect();

        // Thermal sensors & CPU Temperature
        self.snapshot.temps = self
            .components
            .list()
            .iter()
            .map(|c| TempSensor {
                label: c.label().to_string(),
                temp_c: c.temperature(),
                max_c: c.max(),
                critical_c: c.critical(),
            })
            .collect();

        self.snapshot.cpu_temp_c = pick_cpu_temp(&self.snapshot.temps);

        // RAM & Swap
        self.snapshot.total_ram = self.sys.total_memory();
        self.snapshot.used_ram = self.sys.used_memory();
        self.snapshot.available_ram = self.sys.available_memory();
        self.snapshot.total_swap = self.sys.total_swap();
        self.snapshot.used_swap = self.sys.used_swap();

        let ram_pct = if self.snapshot.total_ram > 0 {
            (self.snapshot.used_ram as f32 / self.snapshot.total_ram as f32) * 100.0
        } else {
            0.0
        };
        push_history(&mut self.snapshot.ram_history, ram_pct);

        // Disks
        self.snapshot.disks = self
            .disks
            .list()
            .iter()
            .map(|d| DiskInfo {
                name: {
                    let n = d.name().to_string_lossy().to_string();
                    if n.is_empty() {
                        "Local Disk".to_string()
                    } else {
                        n
                    }
                },
                mount_point: d.mount_point().to_string_lossy().to_string(),
                fs_type: d.file_system().to_string_lossy().to_string(),
                kind: match d.kind() {
                    DiskKind::SSD => "SSD".to_string(),
                    DiskKind::HDD => "HDD".to_string(),
                    _ => "Drive".to_string(),
                },
                total_bytes: d.total_space(),
                available_bytes: d.available_space(),
                removable: d.is_removable(),
            })
            .collect();

        // Networks
        self.snapshot.networks = self
            .networks
            .iter()
            .map(|(iface, data)| NetInfo {
                interface: iface.clone(),
                rx_bytes_per_sec: data.received() as f64 / secs,
                tx_bytes_per_sec: data.transmitted() as f64 / secs,
                total_rx: data.total_received(),
                total_tx: data.total_transmitted(),
            })
            .collect();
        self.snapshot
            .networks
            .sort_by(|a, b| a.interface.cmp(&b.interface));

        // Processes
        self.snapshot.processes = self
            .sys
            .processes()
            .iter()
            .map(|(pid, proc_)| ProcessInfo {
                pid: pid.as_u32(),
                name: proc_.name().to_string(),
                cpu_usage: proc_.cpu_usage(),
                memory_bytes: proc_.memory(),
            })
            .collect();
    }

    pub fn export_report(&self) -> String {
        let s = &self.snapshot;
        let mut out = String::new();
        out.push_str("=== MacSys Info - System Report ===\n");
        out.push_str(&format!("Host: {}\n", s.host_name));
        out.push_str(&format!("OS: {} ({})\n", s.os_version, s.arch));
        out.push_str(&format!("Kernel: {}\n", s.kernel_version));
        out.push_str(&format!("Uptime: {}\n\n", format_uptime(s.uptime_secs)));

        out.push_str("--- CPU ---\n");
        out.push_str(&format!("Model: {}\n", s.cpu_brand));
        out.push_str(&format!(
            "Cores: {} Physical / {} Logical\n",
            s.physical_cores, s.logical_cores
        ));
        out.push_str(&format!("Usage: {:.1}%\n", s.global_cpu_usage));
        if let Some(t) = s.cpu_temp_c {
            out.push_str(&format!("CPU Temperature: {:.1} °C\n", t));
        }

        out.push_str("\n--- Memory ---\n");
        out.push_str(&format!(
            "RAM: {} used / {} total\n",
            format_bytes(s.used_ram),
            format_bytes(s.total_ram)
        ));
        out.push_str(&format!(
            "Swap: {} used / {} total\n",
            format_bytes(s.used_swap),
            format_bytes(s.total_swap)
        ));

        out.push_str("\n--- Boot ROM / Firmware ---\n");
        out.push_str(&format!("Firmware Mode: {}\n", s.rom_info.firmware_mode));
        out.push_str(&format!(
            "BIOS/ROM: {} {} ({})\n",
            s.rom_info.bios_vendor, s.rom_info.bios_version, s.rom_info.bios_date
        ));
        out.push_str(&format!(
            "Board: {} {}\n",
            s.rom_info.board_vendor, s.rom_info.board_name
        ));

        out.push_str("\n--- Disks ---\n");
        for d in &s.disks {
            let used = d.total_bytes.saturating_sub(d.available_bytes);
            out.push_str(&format!(
                "{} [{}] ({}, {}): {} / {}\n",
                d.mount_point,
                d.kind,
                d.fs_type,
                d.name,
                format_bytes(used),
                format_bytes(d.total_bytes)
            ));
        }
        out
    }
}

fn push_history(buf: &mut VecDeque<f32>, val: f32) {
    if buf.len() >= HISTORY_LEN {
        buf.pop_front();
    }
    buf.push_back(val.clamp(0.0, 100.0));
}

fn pick_cpu_temp(sensors: &[TempSensor]) -> Option<f32> {
    let preferred = ["cpu", "package", "tctl", "tdie", "core", "soc"];
    for kw in preferred {
        if let Some(found) = sensors
            .iter()
            .find(|s| s.label.to_lowercase().contains(kw) && s.temp_c > 0.0)
        {
            return Some(found.temp_c);
        }
    }
    sensors.iter().find(|s| s.temp_c > 0.0).map(|s| s.temp_c)
}

fn read_rom_firmware_info() -> RomFirmwareInfo {
    #[cfg(target_os = "linux")]
    {
        let read_dmi = |file: &str| -> String {
            std::fs::read_to_string(format!("/sys/class/dmi/id/{}", file))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|_| "N/A".to_string())
        };
        let mode = if std::path::Path::new("/sys/firmware/efi").exists() {
            "UEFI".to_string()
        } else {
            "Legacy BIOS".to_string()
        };
        RomFirmwareInfo {
            bios_vendor: read_dmi("bios_vendor"),
            bios_version: read_dmi("bios_version"),
            bios_date: read_dmi("bios_date"),
            board_vendor: read_dmi("board_vendor"),
            board_name: read_dmi("board_name"),
            firmware_mode: mode,
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        RomFirmwareInfo {
            bios_vendor: "System Firmware".to_string(),
            bios_version: std::env::consts::OS.to_string(),
            bios_date: "N/A".to_string(),
            board_vendor: "Standard PC".to_string(),
            board_name: std::env::consts::ARCH.to_string(),
            firmware_mode: if cfg!(target_os = "macos") {
                "Apple Boot ROM / iBoot".to_string()
            } else {
                "UEFI / BIOS".to_string()
            },
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn format_speed(bytes_per_sec: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    if bytes_per_sec >= MB {
        format!("{:.2} MB/s", bytes_per_sec / MB)
    } else if bytes_per_sec >= KB {
        format!("{:.1} KB/s", bytes_per_sec / KB)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    let s = secs % 60;
    if days > 0 {
        format!("{}d {}h {}m {}s", days, hours, mins, s)
    } else if hours > 0 {
        format!("{}h {}m {}s", hours, mins, s)
    } else {
        format!("{}m {}s", mins, s)
    }
}
