use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::gpu::integrated::{get_integrated_info, IntegratedGpuInfo};
use crate::gpu::nvidia::{get_nvidia_info, NvidiaInfo};
use crate::system::analysis::analyze_resources;
use crate::system::cpu::get_cpu_usage;
use crate::system::memory::{get_memory_usage, MemoryStats};
use crate::system::process::refresh_processes;
use crate::system::storage::store_telemetry;
use crate::system::telemetry::{collect_process_telemetry, ProcessTelemetry};

pub const DEFAULT_REFRESH_MS: u64 = 1000;
pub const TELEMETRY_BATCH_SIZE: usize = 10;
pub const MAX_HISTORY_SAMPLES: usize = 120;

#[derive(Debug, Clone)]
pub struct MonitorConfig {
    pub refresh_interval_ms: u64,
    pub enable_intel_gpu: bool,
    pub enable_telemetry_storage: bool,
    pub paused: bool,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            refresh_interval_ms: DEFAULT_REFRESH_MS,
            enable_intel_gpu: true,
            enable_telemetry_storage: true,
            paused: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StorageStatus {
    pub batch_cycles: usize,
    pub batch_size: usize,
    pub last_file: Option<String>,
    pub last_fingerprint: Option<String>,
    pub last_record_count: usize,
    pub last_error: Option<String>,
}

impl Default for StorageStatus {
    fn default() -> Self {
        Self {
            batch_cycles: 0,
            batch_size: TELEMETRY_BATCH_SIZE,
            last_file: None,
            last_fingerprint: None,
            last_record_count: 0,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub timestamp_unix_ms: u64,
    pub cpu_usage: f32,
    pub memory: MemoryStats,
    pub processes: Vec<ProcessTelemetry>,
    pub nvidia: Result<NvidiaInfo, String>,
    pub intel: Result<IntegratedGpuInfo, String>,
    pub warnings: Vec<&'static str>,
    pub storage: StorageStatus,
}

impl SystemSnapshot {
    pub fn ai_workload_count(&self) -> usize {
        self.processes
            .iter()
            .filter(|p| p.heuristic_label.is_some())
            .count()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SeriesStats {
    pub current: f64,
    pub average: f64,
    pub peak: f64,
    pub samples: usize,
}

#[derive(Debug, Clone)]
pub struct HistoryBuffer {
    capacity: usize,
    pub cpu: VecDeque<f64>,
    pub ram: VecDeque<f64>,
    pub nvidia_gpu: VecDeque<Option<f64>>,
    pub intel_gpu: VecDeque<Option<f64>>,
}

impl Default for HistoryBuffer {
    fn default() -> Self {
        Self::with_capacity(MAX_HISTORY_SAMPLES)
    }
}

impl HistoryBuffer {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            capacity,
            cpu: VecDeque::with_capacity(capacity),
            ram: VecDeque::with_capacity(capacity),
            nvidia_gpu: VecDeque::with_capacity(capacity),
            intel_gpu: VecDeque::with_capacity(capacity),
        }
    }

    pub fn push(&mut self, snapshot: &SystemSnapshot) {
        push_bounded(&mut self.cpu, snapshot.cpu_usage as f64, self.capacity);
        push_bounded(&mut self.ram, snapshot.memory.usage_percent, self.capacity);
        push_bounded(
            &mut self.nvidia_gpu,
            snapshot.nvidia.as_ref().ok().map(|n| n.utilization as f64),
            self.capacity,
        );
        push_bounded(
            &mut self.intel_gpu,
            snapshot.intel.as_ref().ok().map(|i| i.render_usage),
            self.capacity,
        );
    }

    pub fn clear(&mut self) {
        self.cpu.clear();
        self.ram.clear();
        self.nvidia_gpu.clear();
        self.intel_gpu.clear();
    }

    pub fn len(&self) -> usize {
        self.cpu.len()
    }

    pub fn cpu_stats(&self) -> Option<SeriesStats> {
        compute_stats(self.cpu.iter().copied())
    }

    pub fn ram_stats(&self) -> Option<SeriesStats> {
        compute_stats(self.ram.iter().copied())
    }

    pub fn nvidia_stats(&self) -> Option<SeriesStats> {
        compute_stats(self.nvidia_gpu.iter().flatten().copied())
    }

    pub fn intel_stats(&self) -> Option<SeriesStats> {
        compute_stats(self.intel_gpu.iter().flatten().copied())
    }
}

fn push_bounded<T>(queue: &mut VecDeque<T>, value: T, capacity: usize) {
    if capacity == 0 {
        return;
    }
    if queue.len() >= capacity {
        queue.pop_front();
    }
    queue.push_back(value);
}

fn compute_stats<I>(iter: I) -> Option<SeriesStats>
where
    I: Iterator<Item = f64>,
{
    let mut sum = 0.0;
    let mut peak = f64::NEG_INFINITY;
    let mut current = 0.0;
    let mut count = 0usize;

    for val in iter {
        sum += val;
        if val > peak {
            peak = val;
        }
        current = val;
        count += 1;
    }

    if count == 0 {
        None
    } else {
        Some(SeriesStats {
            current,
            average: sum / count as f64,
            peak,
            samples: count,
        })
    }
}

pub struct MonitorHandle {
    pub receiver: mpsc::Receiver<SystemSnapshot>,
    pub config: Arc<Mutex<MonitorConfig>>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl MonitorHandle {
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for MonitorHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn start_monitor_thread() -> MonitorHandle {
    let (tx, rx) = mpsc::channel::<SystemSnapshot>();
    let config = Arc::new(Mutex::new(MonitorConfig::default()));
    let stop_flag = Arc::new(AtomicBool::new(false));

    let worker_config = Arc::clone(&config);
    let worker_stop = Arc::clone(&stop_flag);

    let worker = thread::Builder::new()
        .name("airm-monitor".to_string())
        .spawn(move || {
            run_monitor_loop(tx, worker_config, worker_stop);
        })
        .expect("Failed to spawn monitoring thread");

    MonitorHandle {
        receiver: rx,
        config,
        stop_flag,
        worker: Some(worker),
    }
}

fn run_monitor_loop(
    tx: mpsc::Sender<SystemSnapshot>,
    config: Arc<Mutex<MonitorConfig>>,
    stop_flag: Arc<AtomicBool>,
) {
    let mut sys = match sysinfo::System::new_all() {
        Ok(sys) => sys,
        Err(err) => {
            eprintln!("Failed to initialize sysinfo::System: {err}");
            return;
        }
    };

    // Prime CPU usage diff right away so the first visible sample is meaningful.
    thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);

    // Poll Intel integrated GPU asynchronously on its own thread because `intel_gpu_top`
    // samples over 2 seconds when permitted, and we must not stall UI/CPU/process updates.
    let latest_intel: Arc<Mutex<Result<IntegratedGpuInfo, String>>> =
        Arc::new(Mutex::new(Err("Waiting for Intel GPU sample...".to_string())));
    let intel_stop = Arc::clone(&stop_flag);
    let intel_config = Arc::clone(&config);
    let intel_state = Arc::clone(&latest_intel);

    let intel_thread = thread::Builder::new()
        .name("airm-intel-gpu".to_string())
        .spawn(move || {
            while !intel_stop.load(Ordering::Relaxed) {
                let (enabled, paused, interval_ms) = {
                    let cfg = intel_config.lock().unwrap_or_else(|e| e.into_inner());
                    (cfg.enable_intel_gpu, cfg.paused, cfg.refresh_interval_ms)
                };

                if !enabled {
                    if let Ok(mut guard) = intel_state.lock() {
                        *guard = Err("Intel GPU monitoring disabled in Settings".to_string());
                    }
                    sleep_interruptible(Duration::from_millis(250), &intel_stop);
                    continue;
                }

                if paused {
                    sleep_interruptible(Duration::from_millis(200), &intel_stop);
                    continue;
                }

                let sample = get_integrated_info();
                if let Ok(mut guard) = intel_state.lock() {
                    *guard = sample;
                }

                let wait_ms = interval_ms.max(1000);
                sleep_interruptible(Duration::from_millis(wait_ms), &intel_stop);
            }
        })
        .ok();

    let mut telemetry_batch: Vec<ProcessTelemetry> = Vec::new();
    let mut storage_status = StorageStatus::default();

    while !stop_flag.load(Ordering::Relaxed) {
        let cycle_start = Instant::now();
        let cfg = config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();

        if cfg.paused {
            sleep_interruptible(Duration::from_millis(150), &stop_flag);
            continue;
        }

        let timestamp_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let cpu_usage = get_cpu_usage(&mut sys);
        let memory = get_memory_usage(&mut sys);
        refresh_processes(&mut sys);
        let processes = collect_process_telemetry(&sys);

        if cfg.enable_telemetry_storage {
            telemetry_batch.extend(processes.iter().cloned());
            storage_status.batch_cycles += 1;

            if storage_status.batch_cycles >= TELEMETRY_BATCH_SIZE {
                let mut output_path = PathBuf::from("data/telemetry");
                output_path.push(format!("telemetry_{}.json.zst", timestamp_unix_ms));

                match store_telemetry(&telemetry_batch, &output_path) {
                    Ok(fingerprint) => {
                        storage_status.last_file = Some(output_path.display().to_string());
                        storage_status.last_fingerprint = Some(fingerprint);
                        storage_status.last_record_count = telemetry_batch.len();
                        storage_status.last_error = None;
                        telemetry_batch.clear();
                        storage_status.batch_cycles = 0;
                    }
                    Err(err) => {
                        storage_status.last_error = Some(err);
                    }
                }
            }
        }

        let nvidia = get_nvidia_info();
        let nvidia_usage = nvidia.as_ref().ok().map(|info| info.utilization);

        let intel = if cfg.enable_intel_gpu {
            latest_intel
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| Err("Intel GPU state lock poisoned".to_string()))
        } else {
            Err("Intel GPU monitoring disabled in Settings".to_string())
        };
        let intel_usage = intel.as_ref().ok().map(|info| info.render_usage);

        let warnings = analyze_resources(cpu_usage, memory.usage_percent, nvidia_usage, intel_usage);

        let snapshot = SystemSnapshot {
            timestamp_unix_ms,
            cpu_usage,
            memory,
            processes,
            nvidia,
            intel,
            warnings,
            storage: storage_status.clone(),
        };

        if tx.send(snapshot).is_err() {
            break;
        }

        let target = Duration::from_millis(cfg.refresh_interval_ms.max(250));
        let elapsed = cycle_start.elapsed();
        if elapsed < target {
            sleep_interruptible(target - elapsed, &stop_flag);
        }
    }

    if let Some(handle) = intel_thread {
        let _ = handle.join();
    }
}

fn sleep_interruptible(total: Duration, stop_flag: &AtomicBool) {
    let step = Duration::from_millis(100);
    let mut remaining = total;
    while remaining > Duration::ZERO && !stop_flag.load(Ordering::Relaxed) {
        let chunk = remaining.min(step);
        thread::sleep(chunk);
        remaining = remaining.saturating_sub(chunk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot(cpu: f32, ram_pct: f64, nv: Option<u32>, intel: Option<f64>) -> SystemSnapshot {
        SystemSnapshot {
            timestamp_unix_ms: 1_700_000_000_000,
            cpu_usage: cpu,
            memory: MemoryStats {
                total: 16 * 1024 * 1024 * 1024,
                used: 8 * 1024 * 1024 * 1024,
                available: 8 * 1024 * 1024 * 1024,
                usage_percent: ram_pct,
            },
            processes: vec![],
            nvidia: nv
                .map(|u| NvidiaInfo {
                    utilization: u,
                    memory_used: 512,
                    memory_total: 6144,
                    temperature: 48.0,
                    power_draw: 12.5,
                })
                .ok_or_else(|| "nvidia unavailable".to_string()),
            intel: intel
                .map(|r| IntegratedGpuInfo {
                    render_usage: r,
                    blitter_usage: 0.0,
                    video_usage: 0.0,
                    video_enhance_usage: 0.0,
                    gpu_power: 1.0,
                    package_power: 6.0,
                    rc6: 90.0,
                })
                .ok_or_else(|| "intel unavailable".to_string()),
            warnings: vec![],
            storage: StorageStatus::default(),
        }
    }

    #[test]
    fn history_buffer_bounds_and_computes_stats() {
        let mut history = HistoryBuffer::with_capacity(3);
        history.push(&sample_snapshot(20.0, 40.0, Some(10), None));
        history.push(&sample_snapshot(40.0, 50.0, Some(30), None));
        history.push(&sample_snapshot(60.0, 60.0, None, None));
        history.push(&sample_snapshot(80.0, 70.0, Some(50), None));

        assert_eq!(history.len(), 3);
        let cpu = history.cpu_stats().unwrap();
        assert_eq!(cpu.samples, 3);
        assert!((cpu.current - 80.0).abs() < 1e-6);
        assert!((cpu.average - 60.0).abs() < 1e-6);
        assert!((cpu.peak - 80.0).abs() < 1e-6);

        let nv = history.nvidia_stats().unwrap();
        assert_eq!(nv.samples, 2);
        assert!((nv.average - 40.0).abs() < 1e-6);
        assert!(history.intel_stats().is_none());
    }
}
