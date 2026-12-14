
use serde::Serialize;
use std::time::Instant;
use sysinfo::{Networks, System};

use super::gpu_monitor::GpuMonitor;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetrics {
    pub cpu_usage: f32,

    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_usage: f32,

    pub download_bytes_per_sec: f64,
    pub upload_bytes_per_sec: f64,

    pub gpu_usage: Option<f32>,
}

pub struct MonitorState {
    system: System,
    networks: Networks,
    gpu: GpuMonitor,
    last_network_sample: Instant,
}

impl MonitorState {
    pub fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_memory();
        system.refresh_cpu_usage();

        let mut networks = Networks::new_with_refreshed_list();
        networks.refresh(true);

        Self {
            system,
            networks,
            gpu: GpuMonitor::new(),
            last_network_sample: Instant::now(),
        }
    }

    pub fn collect(&mut self) -> SystemMetrics {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();

        self.networks.refresh(true);

        let now = Instant::now();

        let elapsed = now
            .duration_since(self.last_network_sample)
            .as_secs_f64()
            .max(0.001);

        let received: u64 = self.networks
            .iter()
            .map(|(_, network)| network.received())
            .sum();

        let transmitted: u64 = self.networks
            .iter()
            .map(|(_, network)| network.transmitted())
            .sum();

        self.last_network_sample = now;

        let ram_total = self.system.total_memory();
        let ram_used = self.system.used_memory();

        let ram_usage = if ram_total > 0 {
            (ram_used as f32 / ram_total as f32) * 100.0
        } else {
            0.0
        };

        SystemMetrics {
            cpu_usage: self.system.global_cpu_usage().clamp(0.0, 100.0),

            ram_used_mb: ram_used / 1024 / 1024,
            ram_total_mb: ram_total / 1024 / 1024,
            ram_usage: ram_usage.clamp(0.0, 100.0),

            download_bytes_per_sec: received as f64 / elapsed,
            upload_bytes_per_sec: transmitted as f64 / elapsed,

            gpu_usage: self.gpu.collect(),
        }
    }
}
