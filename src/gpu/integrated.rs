use serde_json::Value;
use std::process::Command;

const INTEL_DRM_DEVICE: &str = "drm:/dev/dri/card1";

#[derive(Debug, Clone)]
pub struct IntegratedGpuInfo {
    pub render_usage: f64,
    pub blitter_usage: f64,
    pub video_usage: f64,
    pub video_enhance_usage: f64,
    pub gpu_power: f64,
    pub package_power: f64,
    pub rc6: f64,
}

// Read a numeric value from a nested JSON object.
fn read_metric(data: &Value, path: &[&str]) -> Result<f64, String> {
    let mut current = data;

    for key in path {
        current = current
            .get(*key)
            .ok_or_else(|| format!("Missing telemetry field: {}", key))?;
    }

    current
        .as_f64()
        .ok_or_else(|| format!("Invalid numeric telemetry: {:?}", path))
}

pub fn parse_integrated_json(stdout: &[u8]) -> Result<IntegratedGpuInfo, String> {
    let data: Value = serde_json::from_slice(stdout)
        .map_err(|e| format!("Intel JSON parsing failed: {}", e))?;

    // Use the latest sample, avoiding the initial short sample.
    let samples = data
        .as_array()
        .ok_or("Expected an array of Intel GPU samples")?;

    let latest = samples
        .last()
        .ok_or("No Intel GPU telemetry samples received")?;

    Ok(IntegratedGpuInfo {
        render_usage: read_metric(latest, &["engines", "Render/3D", "busy"])?,

        blitter_usage: read_metric(latest, &["engines", "Blitter", "busy"])?,

        video_usage: read_metric(latest, &["engines", "Video", "busy"])?,

        video_enhance_usage: read_metric(latest, &["engines", "VideoEnhance", "busy"])?,

        gpu_power: read_metric(latest, &["power", "GPU"])?,

        package_power: read_metric(latest, &["power", "Package"])?,

        rc6: read_metric(latest, &["rc6", "value"])?,
    })
}

fn format_intel_error(stderr: &str) -> String {
    let trimmed = stderr.trim();
    if trimmed.contains("Permission denied") || trimmed.contains("CAP_PERFMON") {
        "Failed to initialize PMU (Permission denied) — grant CAP_PERFMON to intel_gpu_top"
            .to_string()
    } else if trimmed.is_empty() {
        "intel_gpu_top exited with an unknown error".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn get_integrated_info() -> Result<IntegratedGpuInfo, String> {
    let output = Command::new("intel_gpu_top")
        .arg("-J")
        .arg("-d")
        .arg(INTEL_DRM_DEVICE)
        .arg("-s")
        .arg("1000")
        .arg("-n")
        .arg("2")
        .output()
        .map_err(|e| format!("Intel GPU telemetry execution failed: {}", e))?;

    if !output.status.success() {
        return Err(format_intel_error(&String::from_utf8_lossy(&output.stderr)));
    }

    parse_integrated_json(&output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_intel_gpu_top_json_using_latest_sample() {
        let sample = br#"[
            {
                "period": { "duration": 10.0, "unit": "ms" },
                "rc6": { "value": 100.0, "unit": "%" },
                "power": { "GPU": 0.0, "Package": 5.0 },
                "engines": {
                    "Render/3D": { "busy": 0.0 },
                    "Blitter": { "busy": 0.0 },
                    "Video": { "busy": 0.0 },
                    "VideoEnhance": { "busy": 0.0 }
                }
            },
            {
                "period": { "duration": 1000.0, "unit": "ms" },
                "rc6": { "value": 82.5, "unit": "%" },
                "power": { "GPU": 1.45, "Package": 11.20 },
                "engines": {
                    "Render/3D": { "busy": 14.2 },
                    "Blitter": { "busy": 2.5 },
                    "Video": { "busy": 8.0 },
                    "VideoEnhance": { "busy": 1.1 }
                }
            }
        ]"#;

        let info = parse_integrated_json(sample).expect("Valid intel_gpu_top JSON should parse");
        assert!((info.render_usage - 14.2).abs() < 1e-6);
        assert!((info.blitter_usage - 2.5).abs() < 1e-6);
        assert!((info.video_usage - 8.0).abs() < 1e-6);
        assert!((info.video_enhance_usage - 1.1).abs() < 1e-6);
        assert!((info.gpu_power - 1.45).abs() < 1e-6);
        assert!((info.package_power - 11.20).abs() < 1e-6);
        assert!((info.rc6 - 82.5).abs() < 1e-6);
    }

    #[test]
    fn rejects_empty_or_invalid_json() {
        assert!(parse_integrated_json(b"[]").is_err());
        assert!(parse_integrated_json(b"{}").is_err());
        assert!(parse_integrated_json(b"not json").is_err());
    }

    #[test]
    fn formats_pmu_permission_denied_clearly() {
        let stderr = "Failed to initialize PMU! (Permission denied)\n\nWhen running as a normal user CAP_PERFMON is required to access performance\nmonitoring.";
        let formatted = format_intel_error(stderr);
        assert!(formatted.contains("Permission denied"));
        assert!(formatted.contains("CAP_PERFMON"));
    }
}
