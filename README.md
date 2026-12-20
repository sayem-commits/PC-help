# MacSys Info

A macOS-inspired real-time PC System Information & Activity Monitor built in **100% Rust** (`eframe`/`egui` + `sysinfo`).

## Features
- **macOS UI**: Custom draggable titlebar with traffic lights, sidebar navigation, Light/Dark themes
- **Real-Time CPU & Temperature**: Per-core bars, usage graph, and thermal sensor readings (°C / °F)
- **Real-Time RAM & Swap**: Live memory usage history graph
- **Storage & Boot ROM**: Mounted drives (SSD/HDD, filesystem, usage) + BIOS/UEFI firmware info
- **Network & Processes**: Live interface throughput and searchable/sortable Activity Monitor
- **Report Export**: Export hardware & live snapshot to `macsys_report.txt`

## Run Locally
```bash
cargo run --release
