use std::collections::VecDeque;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

use crate::system_monitor::{format_bytes, format_speed, format_uptime, SystemMonitor};
use crate::theme::{AppTheme, Palette};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    CpuThermal,
    Memory,
    StorageRom,
    Network,
    Processes,
    Options,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TempUnit {
    Celsius,
    Fahrenheit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcessSort {
    CpuDesc,
    MemDesc,
    NameAsc,
}

pub struct MacSysApp {
    monitor: SystemMonitor,
    active_tab: Tab,
    theme: AppTheme,
    refresh_ms: u64,
    temp_unit: TempUnit,
    process_filter: String,
    process_sort: ProcessSort,
    export_status: Option<String>,
}

impl MacSysApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let theme = AppTheme::Dark;
        theme.apply(&cc.egui_ctx);
        Self {
            monitor: SystemMonitor::new(),
            active_tab: Tab::Overview,
            theme,
            refresh_ms: 1000,
            temp_unit: TempUnit::Celsius,
            process_filter: String::new(),
            process_sort: ProcessSort::CpuDesc,
            export_status: None,
        }
    }

    fn format_temp(&self, temp_c: f32) -> String {
        match self.temp_unit {
            TempUnit::Celsius => format!("{:.1} °C", temp_c),
            TempUnit::Fahrenheit => format!("{:.1} °F", temp_c * 9.0 / 5.0 + 32.0),
        }
    }

    fn temp_color(&self, temp_c: f32, p: &Palette) -> Color32 {
        if temp_c >= 85.0 {
            p.red
        } else if temp_c >= 68.0 {
            p.orange
        } else {
            p.green
        }
    }
}

impl eframe::App for MacSysApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.theme.apply(ctx);
        self.monitor.refresh(Duration::from_millis(self.refresh_ms));
        ctx.request_repaint_after(Duration::from_millis(self.refresh_ms));

        let p = self.theme.palette();

        // Top macOS-style custom draggable titlebar
        egui::TopBottomPanel::top("macos_titlebar")
            .exact_height(40.0)
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0, p.card_border)),
            )
            .show(ctx, |ui| {
                self.draw_titlebar(ui, ctx, &p);
            });

        // Left macOS-style Sidebar
        egui::SidePanel::left("macos_sidebar")
            .exact_width(210.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar_bg)
                    .inner_margin(egui::Margin::symmetric(12.0, 14.0))
                    .stroke(Stroke::new(1.0, p.card_border)),
            )
            .show(ctx, |ui| {
                self.draw_sidebar(ui, &p);
            });

        // Main Content Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.window_bg)
                    .inner_margin(egui::Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.active_tab {
                    Tab::Overview => self.draw_overview(ui, &p),
                    Tab::CpuThermal => self.draw_cpu_thermal(ui, &p),
                    Tab::Memory => self.draw_memory(ui, &p),
                    Tab::StorageRom => self.draw_storage_rom(ui, &p),
                    Tab::Network => self.draw_network(ui, &p),
                    Tab::Processes => self.draw_processes(ui, &p),
                    Tab::Options => self.draw_options(ui, &p),
                });
            });
    }
}

impl MacSysApp {
    fn draw_titlebar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let title_rect = ui.max_rect();
        let drag_resp = ui.interact(title_rect, ui.id().with("title_drag"), Sense::drag());
        if drag_resp.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        ui.horizontal_centered(|ui| {
            ui.add_space(14.0);
            // macOS Traffic Light Buttons
            if traffic_light_btn(ui, Color32::from_rgb(255, 95, 86), "Close").clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ui.add_space(4.0);
            if traffic_light_btn(ui, Color32::from_rgb(255, 189, 46), "Minimize").clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            ui.add_space(4.0);
            if traffic_light_btn(ui, Color32::from_rgb(39, 201, 63), "Maximize").clicked() {
                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
            }

            ui.add_space(20.0);
            ui.label(
                egui::RichText::new("MacSys Info")
                    .strong()
                    .size(14.0)
                    .color(p.text_primary),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(14.0);
                let theme_label = if self.theme == AppTheme::Dark {
                    "☀ Light"
                } else {
                    "🌙 Dark"
                };
                if ui.button(theme_label).clicked() {
                    self.theme = match self.theme {
                        AppTheme::Dark => AppTheme::Light,
                        AppTheme::Light => AppTheme::Dark,
                    };
                }

                ui.add_space(8.0);
                if let Some(t) = self.monitor.snapshot.cpu_temp_c {
                    ui.colored_label(
                        self.temp_color(t, p),
                        format!("🌡 {}", self.format_temp(t)),
                    );
                }
                ui.label(
                    egui::RichText::new(format!(
                        "CPU {:.0}%",
                        self.monitor.snapshot.global_cpu_usage
                    ))
                    .color(p.text_secondary),
                );
            });
        });
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            egui::RichText::new("SYSTEM MONITOR")
                .size(11.0)
                .strong()
                .color(p.text_secondary),
        );
        ui.add_space(8.0);

        let items = [
            (Tab::Overview, "🖥  About This PC"),
            (Tab::CpuThermal, "⚡  CPU & Temp"),
            (Tab::Memory, "🧠  Memory (RAM)"),
            (Tab::StorageRom, "💾  Disk & ROM"),
            (Tab::Network, "🌐  Network"),
            (Tab::Processes, "📊  Activity"),
            (Tab::Options, "⚙  Preferences"),
        ];

        for (tab, label) in items {
            let selected = self.active_tab == tab;
            let fill = if selected {
                p.accent_soft
            } else {
                Color32::TRANSPARENT
            };
            let text_color = if selected { p.accent } else { p.text_primary };

            let btn = egui::Button::new(
                egui::RichText::new(label).size(13.5).color(text_color),
            )
            .fill(fill)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(8.0))
            .min_size(Vec2::new(ui.available_width(), 34.0));

            if ui.add(btn).clicked() {
                self.active_tab = tab;
            }
            ui.add_space(3.0);
        }

        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Uptime: {}",
                    format_uptime(self.monitor.snapshot.uptime_secs)
                ))
                .size(11.5)
                .color(p.text_secondary),
            );
            ui.label(
                egui::RichText::new(&self.monitor.snapshot.host_name)
                    .size(12.0)
                    .strong()
                    .color(p.text_primary),
            );
        });
    }

    fn draw_overview(&self, ui: &mut egui::Ui, p: &Palette) {
        let s = &self.monitor.snapshot;
        section_header(ui, "About This PC", "Real-time hardware & OS summary", p);

        // Hero macOS-style System Card
        card_frame(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(&s.os_version)
                            .size(22.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.label(
                        egui::RichText::new(format!("{} • Kernel {}", s.host_name, s.kernel_version))
                            .size(13.0)
                            .color(p.text_secondary),
                    );
                });
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);

            egui::Grid::new("overview_specs")
                .num_columns(2)
                .spacing([30.0, 8.0])
                .show(ui, |ui| {
                    spec_row(ui, "Processor", &s.cpu_brand, p);
                    spec_row(
                        ui,
                        "Cores",
                        &format!("{} Physical / {} Logical", s.physical_cores, s.logical_cores),
                        p,
                    );
                    spec_row(ui, "Memory (RAM)", &format_bytes(s.total_ram), p);
                    spec_row(
                        ui,
                        "Boot ROM / BIOS",
                        &format!("{} ({} {})", s.rom_info.firmware_mode, s.rom_info.bios_vendor, s.rom_info.bios_version),
                        p,
                    );
                    spec_row(ui, "Architecture", &s.arch, p);
                    spec_row(ui, "Uptime", &format_uptime(s.uptime_secs), p);
                });
        });

        ui.add_space(14.0);

        // Quick Live Gauges Row
        ui.columns(3, |cols| {
            card_frame(p).show(&mut cols[0], |ui| {
                ui.label(egui::RichText::new("CPU Usage").color(p.text_secondary));
                ui.label(
                    egui::RichText::new(format!("{:.1}%", s.global_cpu_usage))
                        .size(26.0)
                        .strong()
                        .color(p.accent),
                );
                progress_bar(ui, s.global_cpu_usage / 100.0, p.accent, p);
            });

            card_frame(p).show(&mut cols[1], |ui| {
                ui.label(egui::RichText::new("CPU Temperature").color(p.text_secondary));
                if let Some(temp) = s.cpu_temp_c {
                    let col = self.temp_color(temp, p);
                    ui.label(
                        egui::RichText::new(self.format_temp(temp))
                            .size(26.0)
                            .strong()
                            .color(col),
                    );
                    progress_bar(ui, (temp / 105.0).clamp(0.0, 1.0), col, p);
                } else {
                    ui.label(
                        egui::RichText::new("N/A")
                            .size(26.0)
                            .strong()
                            .color(p.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new("Sensor requires admin/Linux hwmon")
                            .size(11.0)
                            .color(p.text_secondary),
                    );
                }
            });

            card_frame(p).show(&mut cols[2], |ui| {
                let ram_pct = if s.total_ram > 0 {
                    (s.used_ram as f32 / s.total_ram as f32) * 100.0
                } else {
                    0.0
                };
                ui.label(egui::RichText::new("Memory Used").color(p.text_secondary));
                ui.label(
                    egui::RichText::new(format!("{:.1}%", ram_pct))
                        .size(26.0)
                        .strong()
                        .color(p.green),
                );
                progress_bar(ui, ram_pct / 100.0, p.green, p);
            });
        });
    }

    fn draw_cpu_thermal(&self, ui: &mut egui::Ui, p: &Palette) {
        let s = &self.monitor.snapshot;
        section_header(ui, "CPU & Thermal Sensors", &s.cpu_brand, p);

        card_frame(p).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("Overall Utilization: {:.1}%", s.global_cpu_usage))
                        .strong()
                        .size(15.0)
                        .color(p.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(t) = s.cpu_temp_c {
                        ui.colored_label(
                            self.temp_color(t, p),
                            format!("Package Temp: {}", self.format_temp(t)),
                        );
                    }
                });
            });
            ui.add_space(8.0);
            draw_history_graph(ui, &s.cpu_history, p.accent, p, 110.0);
        });

        ui.add_space(12.0);

        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Per-Core Activity")
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(8.0);
            for core in &s.cores {
                ui.horizontal(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(&core.name)
                            .monospace()
                            .color(p.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:>5.1}%", core.usage))
                            .monospace()
                            .color(p.text_primary),
                    );
                    ui.label(
                        egui::RichText::new(format!("({} MHz)", core.frequency_mhz))
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                });
                progress_bar(ui, core.usage / 100.0, p.accent, p);
                ui.add_space(4.0);
            }
        });

        ui.add_space(12.0);

        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Hardware Thermal Sensors")
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(6.0);
            if s.temps.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "No thermal sensors exposed by OS (on Windows, run as Administrator or use Linux/macOS).",
                    )
                    .color(p.text_secondary),
                );
            } else {
                egui::Grid::new("temp_grid")
                    .num_columns(4)
                    .spacing([24.0, 6.0])
                    .show(ui, |ui| {
                        ui.strong("Sensor");
                        ui.strong("Current");
                        ui.strong("Peak");
                        ui.strong("Critical");
                        ui.end_row();

                        for sensor in &s.temps {
                            ui.label(&sensor.label);
                            ui.colored_label(
                                self.temp_color(sensor.temp_c, p),
                                self.format_temp(sensor.temp_c),
                            );
                            ui.label(self.format_temp(sensor.max_c));
                            ui.label(
                                sensor
                                    .critical_c
                                    .map(|c| self.format_temp(c))
                                    .unwrap_or_else(|| "—".into()),
                            );
                            ui.end_row();
                        }
                    });
            }
        });
    }

    fn draw_memory(&self, ui: &mut egui::Ui, p: &Palette) {
        let s = &self.monitor.snapshot;
        section_header(ui, "Memory (RAM & Swap)", "Real-time physical and virtual memory", p);

        let ram_pct = if s.total_ram > 0 {
            (s.used_ram as f32 / s.total_ram as f32) * 100.0
        } else {
            0.0
        };

        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Physical RAM: {} / {} ({:.1}%)",
                    format_bytes(s.used_ram),
                    format_bytes(s.total_ram),
                    ram_pct
                ))
                .strong()
                .size(15.0)
                .color(p.text_primary),
            );
            ui.add_space(8.0);
            draw_history_graph(ui, &s.ram_history, p.green, p, 110.0);
            ui.add_space(10.0);

            ui.columns(3, |cols| {
                metric_box(&mut cols[0], "Used", &format_bytes(s.used_ram), p);
                metric_box(&mut cols[1], "Available", &format_bytes(s.available_ram), p);
                metric_box(&mut cols[2], "Total Installed", &format_bytes(s.total_ram), p);
            });
        });

        ui.add_space(12.0);

        let swap_pct = if s.total_swap > 0 {
            s.used_swap as f32 / s.total_swap as f32
        } else {
            0.0
        };
        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Swap Memory")
                    .strong()
                    .color(p.text_primary),
            );
            ui.add_space(6.0);
            ui.label(format!(
                "{} used of {}",
                format_bytes(s.used_swap),
                format_bytes(s.total_swap)
            ));
            progress_bar(ui, swap_pct, p.orange, p);
        });
    }

    fn draw_storage_rom(&self, ui: &mut egui::Ui, p: &Palette) {
        let s = &self.monitor.snapshot;
        section_header(ui, "Storage & Boot ROM", "Mounted disks and BIOS/UEFI firmware", p);

        // ROM / BIOS Card
        card_frame(p).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Boot ROM / BIOS / Motherboard")
                    .strong()
                    .size(15.0)
                    .color(p.text_primary),
            );
            ui.add_space(8.0);
            egui::Grid::new("rom_grid")
                .num_columns(2)
                .spacing([28.0, 6.0])
                .show(ui, |ui| {
                    spec_row(ui, "Firmware Mode", &s.rom_info.firmware_mode, p);
                    spec_row(ui, "ROM / BIOS Vendor", &s.rom_info.bios_vendor, p);
                    spec_row(ui, "ROM / BIOS Version", &s.rom_info.bios_version, p);
                    spec_row(ui, "Release Date", &s.rom_info.bios_date, p);
                    spec_row(
                        ui,
                        "Motherboard",
                        &format!("{} {}", s.rom_info.board_vendor, s.rom_info.board_name),
                        p,
                    );
                });
        });

        ui.add_space(12.0);

        // Disks
        for disk in &s.disks {
            let used = disk.total_bytes.saturating_sub(disk.available_bytes);
            let frac = if disk.total_bytes > 0 {
                used as f32 / disk.total_bytes as f32
            } else {
                0.0
            };

            card_frame(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} ({})", disk.mount_point, disk.kind))
                            .strong()
                            .size(15.0)
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} • {}{}",
                                disk.fs_type,
                                disk.name,
                                if disk.removable { " • Removable" } else { "" }
                            ))
                            .size(12.0)
                            .color(p.text_secondary),
                        );
                    });
                });
                ui.add_space(6.0);
                let bar_col = if frac > 0.9 { p.red } else { p.accent };
                progress_bar(ui, frac, bar_col, p);
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} used • {} free • {} total ({:.1}%)",
                        format_bytes(used),
                        format_bytes(disk.available_bytes),
                        format_bytes(disk.total_bytes),
                        frac * 100.0
                    ))
                    .size(12.5)
                    .color(p.text_secondary),
                );
            });
            ui.add_space(8.0);
        }
    }

    fn draw_network(&self, ui: &mut egui::Ui, p: &Palette) {
        let s = &self.monitor.snapshot;
        section_header(ui, "Network Interfaces", "Live download and upload throughput", p);

        if s.networks.is_empty() {
            card_frame(p).show(ui, |ui| {
                ui.label("No active network interfaces detected.");
            });
            return;
        }

        for net in &s.networks {
            card_frame(p).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(&net.interface)
                        .strong()
                        .size(15.0)
                        .color(p.text_primary),
                );
                ui.add_space(6.0);
                ui.columns(4, |cols| {
                    metric_box(&mut cols[0], "Download", &format_speed(net.rx_bytes_per_sec), p);
                    metric_box(&mut cols[1], "Upload", &format_speed(net.tx_bytes_per_sec), p);
                    metric_box(&mut cols[2], "Total RX", &format_bytes(net.total_rx), p);
                    metric_box(&mut cols[3], "Total TX", &format_bytes(net.total_tx), p);
                });
            });
            ui.add_space(8.0);
        }
    }

    fn draw_processes(&mut self, ui: &mut egui::Ui, p: &Palette) {
        section_header(ui, "Activity Monitor", "Live running processes", p);

        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.text_edit_singleline(&mut self.process_filter);

            ui.add_space(12.0);
            ui.label("Sort by:");
            ui.selectable_value(&mut self.process_sort, ProcessSort::CpuDesc, "CPU %");
            ui.selectable_value(&mut self.process_sort, ProcessSort::MemDesc, "Memory");
            ui.selectable_value(&mut self.process_sort, ProcessSort::NameAsc, "Name");
        });
        ui.add_space(10.0);

        let filter_lower = self.process_filter.to_lowercase();
        let mut procs: Vec<_> = self
            .monitor
            .snapshot
            .processes
            .iter()
            .filter(|pr| filter_lower.is_empty() || pr.name.to_lowercase().contains(&filter_lower))
            .cloned()
            .collect();

        match self.process_sort {
            ProcessSort::CpuDesc => procs.sort_by(|a, b| b.cpu_usage.total_cmp(&a.cpu_usage)),
            ProcessSort::MemDesc => procs.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes)),
            ProcessSort::NameAsc => procs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }

        card_frame(p).show(ui, |ui| {
            egui::Grid::new("proc_table")
                .num_columns(4)
                .striped(true)
                .spacing([24.0, 6.0])
                .show(ui, |ui| {
                    ui.strong("PID");
                    ui.strong("Process Name");
                    ui.strong("CPU %");
                    ui.strong("Memory");
                    ui.end_row();

                    for pr in procs.into_iter().take(60) {
                        ui.label(egui::RichText::new(pr.pid.to_string()).monospace());
                        ui.label(&pr.name);
                        ui.label(format!("{:.1}%", pr.cpu_usage));
                        ui.label(format_bytes(pr.memory_bytes));
                        ui.end_row();
                    }
                });
        });
    }

    fn draw_options(&mut self, ui: &mut egui::Ui, p: &Palette) {
        section_header(ui, "Preferences", "Customize MacSys Info behavior", p);

        card_frame(p).show(ui, |ui| {
            ui.label(egui::RichText::new("Appearance").strong().color(p.text_primary));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.theme, AppTheme::Dark, "macOS Dark");
                ui.selectable_value(&mut self.theme, AppTheme::Light, "macOS Light");
            });

            ui.add_space(12.0);
            ui.label(egui::RichText::new("Refresh Interval").strong().color(p.text_primary));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.refresh_ms, 500, "Fast (0.5s)");
                ui.selectable_value(&mut self.refresh_ms, 1000, "Normal (1.0s)");
                ui.selectable_value(&mut self.refresh_ms, 2000, "Battery Saver (2.0s)");
            });

            ui.add_space(12.0);
            ui.label(egui::RichText::new("Temperature Unit").strong().color(p.text_primary));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.temp_unit, TempUnit::Celsius, "Celsius (°C)");
                ui.selectable_value(&mut self.temp_unit, TempUnit::Fahrenheit, "Fahrenheit (°F)");
            });

            ui.add_space(16.0);
            if ui.button("📄 Export System Report (macsys_report.txt)").clicked() {
                let report = self.monitor.export_report();
                match std::fs::write("macsys_report.txt", report) {
                    Ok(_) => {
                        self.export_status =
                            Some("Saved report to ./macsys_report.txt".to_string())
                    }
                    Err(e) => {
                        self.export_status = Some(format!("Failed to save report: {}", e))
                    }
                }
            }
            if let Some(msg) = &self.export_status {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(msg).color(p.accent));
            }
        });
    }
}

// ---------- UI Helper Widgets ----------

fn traffic_light_btn(ui: &mut egui::Ui, color: Color32, tooltip: &str) -> egui::Response {
    let size = Vec2::splat(13.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let draw_color = if response.hovered() {
        color.linear_multiply(1.15)
    } else {
        color
    };
    ui.painter().circle_filled(rect.center(), 6.0, draw_color);
    response.on_hover_text(tooltip)
}

fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0, p.card_border))
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::same(16.0))
}

fn section_header(ui: &mut egui::Ui, title: &str, subtitle: &str, p: &Palette) {
    ui.label(
        egui::RichText::new(title)
            .size(22.0)
            .strong()
            .color(p.text_primary),
    );
    ui.label(
        egui::RichText::new(subtitle)
            .size(13.0)
            .color(p.text_secondary),
    );
    ui.add_space(14.0);
}

fn spec_row(ui: &mut egui::Ui, key: &str, val: &str, p: &Palette) {
    ui.label(egui::RichText::new(key).color(p.text_secondary));
    ui.label(egui::RichText::new(val).strong().color(p.text_primary));
    ui.end_row();
}

fn metric_box(ui: &mut egui::Ui, label: &str, value: &str, p: &Palette) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(label).size(12.0).color(p.text_secondary));
        ui.label(
            egui::RichText::new(value)
                .size(16.0)
                .strong()
                .color(p.text_primary),
        );
    });
}

fn progress_bar(ui: &mut egui::Ui, fraction: f32, color: Color32, p: &Palette) {
    let frac = fraction.clamp(0.0, 1.0);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 8.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(4.0), p.progress_bg);
    if frac > 0.0 {
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width() * frac, rect.height()));
        painter.rect_filled(fill_rect, Rounding::same(4.0), color);
    }
}

fn draw_history_graph(
    ui: &mut egui::Ui,
    history: &VecDeque<f32>,
    color: Color32,
    p: &Palette,
    height: f32,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, Rounding::same(8.0), p.window_bg);
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0, p.card_border));

    // Horizontal grid lines (25%, 50%, 75%)
    for pct in [0.25, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * pct;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0, p.card_border.linear_multiply(0.5)),
        );
    }

    if history.len() < 2 {
        return;
    }

    let step = rect.width() / (history.len() - 1) as f32;
    let points: Vec<Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, val)| {
            let x = rect.left() + i as f32 * step;
            let y = rect.bottom() - (val.clamp(0.0, 100.0) / 100.0) * (rect.height() - 6.0) - 3.0;
            Pos2::new(x, y)
        })
        .collect();

    painter.add(egui::Shape::line(points, Stroke::new(2.2, color)));
}
