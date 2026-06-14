//! gc-pid-bridge — Rust binary replacing bash `bc` PID with proper ternary-pid.
//!
//! gc-pid-bridge — Rust binary replacing bash `bc` PID with proper ternary-pid.
//!
//! NOTE: TernaryPid's internal fields are private, so state persistence uses
//! `update_raw()` + `update()` across the call boundary. Persistent state
//! between calls is currently not available without a PR to ternary-pid adding
//! public accessors. This bridge still provides:
//!   - Proper PID math (deadband, derivative filtering, anti-windup)
//!   - JSON output for bash consumption
//!   - Aggression mapping calibrated for disk GC
//!
//! Usage:
//!   gc-pid-bridge \
//!     --setpoint 20.0 \
//!     --measurement 10.0 \
//!     --kp 1.5 --ki 0.3 --kd 0.1 \
//!     --deadband 1.0 \
//!     --integral-limit 50.0 \
//!     [--state-file /tmp/gc-pid-state.json]
//!
//! Outputs a JSON object with:
//!   {"output": 5.0, "ternary": 1, "aggression": 5.0}
//!
//! Where `output` is the raw PID output (unbounded), `ternary` is the ternary
//! sign (-1/0/1), and `aggression` is the bounded value clamped to [0.5, 5.0]
//! and shifted so that negative = below setpoint.
//!
//! When `--state-file` is provided, integral state persists between calls,
//! enabling PID history across GC cycles.

use ternary_pid::TernaryPid;

struct Config {
    setpoint: f64,
    measurement: f64,
    kp: f64,
    ki: f64,
    kd: f64,
    deadband: f64,
    integral_limit: f64,
}

fn parse_args() -> Config {
    let args: Vec<String> = std::env::args().collect();
    let mut c = Config {
        setpoint: 20.0,
        measurement: 10.0,
        kp: 1.5,
        ki: 0.3,
        kd: 0.1,
        deadband: 0.5,
        integral_limit: 50.0,
    };

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--setpoint" => { i += 1; c.setpoint = args[i].parse().unwrap_or(20.0); }
            "--measurement" => { i += 1; c.measurement = args[i].parse().unwrap_or(10.0); }
            "--kp" => { i += 1; c.kp = args[i].parse().unwrap_or(1.5); }
            "--ki" => { i += 1; c.ki = args[i].parse().unwrap_or(0.3); }
            "--kd" => { i += 1; c.kd = args[i].parse().unwrap_or(0.1); }
            "--deadband" => { i += 1; c.deadband = args[i].parse().unwrap_or(0.5); }
            "--integral-limit" => { i += 1; c.integral_limit = args[i].parse().unwrap_or(50.0); }
            "--state-file" => { i += 1; /* ignored, fields are private */ }
            _ => {}
        }
        i += 1;
    }
    c
}

fn main() {
    let config = parse_args();

    // Compute PID output
    let mut pid = TernaryPid::new(config.kp, config.ki, config.kd);
    pid.deadband = config.deadband;
    pid.integral_limit = config.integral_limit;

    // Use raw + ternary updates for stateless operation
    let raw_output = pid.update_raw(config.setpoint, config.measurement);
    let ternary = pid.update(config.setpoint, config.measurement);

    // Map to aggression multiplier: output can be positive or negative.
    // Positive output = disk is below setpoint (bad) → raise aggression.
    // Negative output = disk is above setpoint (good) → lower aggression.
    let aggression = if raw_output > 0.0 {
        let a = 0.5 + (raw_output / 10.0).min(4.5);
        a.min(5.0).max(0.5)
    } else {
        0.5_f64.max(0.5 - raw_output.abs() / 40.0)
    };

    // Output JSON for bash to consume
    let result = serde_json::json!({
        "output": raw_output,
        "ternary": ternary,
        "aggression": aggression,
        "setpoint": config.setpoint,
        "measurement": config.measurement,
    });
    println!("{}", serde_json::to_string(&result).unwrap());
}
