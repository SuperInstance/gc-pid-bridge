//! gc-pid-bridge v0.2.0 — Cascade PID bridge for gc-intelligent.sh
//!
//! Replaces the stateless ternary-pid call with rotation-core's CascadePID:
//!   Level 1 — Resource PID (disk governor, gc-pid-bridge calibrated gains)
//!   Level 2 — Cognitive PID (convergence-aware, gain scheduling)
//!
//! Usage (same interface as v0.1.x for bash compatibility):
//!   gc-pid-bridge \
//!     --free-space 0.10 \
//!     --dt 0.1 \
//!     [--kp 5.0 --ki 0.5 --kd 0.2]
//!
//! Outputs JSON:
//!   {"resource_output": -1.2, "cognitive_output": 0.8, "ternary": -1, "aggression": 3.2}
//!
//! `aggression` remains compatible with gc-intelligent.sh's expected range [0.5, 5.0]:
//!   - Resource dominant when disk is under pressure (free < 15%)
//!   - Cognitive modulates when disk is healthy (free > 15%)

use pid_cascade::CascadePID;
use serde_json::json;

struct Config {
    free_space: f32,
    dt: f32,
    confidence: f32,
    kp: Option<f32>,
    ki: Option<f32>,
    kd: Option<f32>,
}

fn parse_args() -> Config {
    let args: Vec<String> = std::env::args().collect();
    let mut c = Config {
        free_space: 0.10,
        dt: 0.1,
        confidence: 0.5,
        kp: None,
        ki: None,
        kd: None,
    };

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--free-space" | "--setpoint" => {
                i += 1;
                c.free_space = args[i].parse().unwrap_or(0.10);
            }
            "--dt" => {
                i += 1;
                c.dt = args[i].parse().unwrap_or(0.1);
            }
            "--confidence" => {
                i += 1;
                c.confidence = args[i].parse().unwrap_or(0.5);
            }
            "--kp" => {
                i += 1;
                c.kp = args[i].parse().ok();
            }
            "--ki" => {
                i += 1;
                c.ki = args[i].parse().ok();
            }
            "--kd" => {
                i += 1;
                c.kd = args[i].parse().ok();
            }
            "--state-file" | "--measurement" => {
                i += 1;
                // Ignored — cascade PID is stateful internally
            }
            _ => {}
        }
        i += 1;
    }
    c
}

fn main() {
    let config = parse_args();
    let mut cascade = CascadePID::new();

    // Override gains if provided (preserves bash-side calibration ability)
    if let Some(kp) = config.kp {
        cascade.resource.kp = kp;
    }
    if let Some(ki) = config.ki {
        cascade.resource.ki = ki;
    }
    if let Some(kd) = config.kd {
        cascade.resource.kd = kd;
    }

    // Run the cascade: returns (resource_output, cognitive_output)
    let (resource_out, cognitive_out) = cascade.update(config.free_space, config.confidence, config.dt);

    // Ternary sign for bash compatibility
    let ternary = if resource_out > 0.0 { 1 } else if resource_out < 0.0 { -1 } else { 0 };

    // Aggression mapping: composite output scaled to [0.5, 5.0]
    let composite = resource_out + cognitive_out * 0.3; // cognitive modulates
    let aggression = if composite > 0.0 {
        (0.5_f32 + (composite / 10.0)).min(5.0) as f64
    } else {
        0.5_f32.max(0.5 - composite.abs() / 40.0) as f64
    };

    let result = json!({
        "resource_output": resource_out,
        "cognitive_output": cognitive_out,
        "ternary": ternary,
        "aggression": aggression as f64,
        "free_space": config.free_space,
    });
    println!("{}", serde_json::to_string(&result).unwrap_or_default());
}
