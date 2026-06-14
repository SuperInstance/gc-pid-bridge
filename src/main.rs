//! gc-pid-bridge v1.2.0 — ARM Neoverse-N1 optimized PID aggression bridge
//!
//! Drop-in binary replacement for bash `bc(1)` PID math in gc-intelligent.sh.
//!
//! Interface:
//!   gc-pid-bridge <current_usage>
//!
//!   - current_usage:  f64  disk usage percentage 0–100
//!   - stdout:         f64  aggression multiplier (0.5–5.0)
//!   - exit code:      0    on success
//!                     1    on bad argument
//!
//! Behind the scenes a stateless PID controller (ternary-pid) computes the
//! aggression from (setpoint=20% free) − (measurement=current_usage%).

use std::process::ExitCode;
use ternary_pid::TernaryPid;

/// Clamp a value between min and max.
fn clamp(val: f64, min: f64, max: f64) -> f64 {
    val.max(min).min(max)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();

    if args.len() != 2 {
        eprintln!("Usage: gc-pid-bridge <current_usage>");
        eprintln!("  current_usage: disk usage percentage 0–100");
        return ExitCode::from(1);
    }

    let current_usage: f64 = match args[1].parse() {
        Ok(v) if (0.0..=100.0).contains(&v) => v,
        Ok(v) => {
            eprintln!("Error: current_usage must be 0–100, got {v}");
            return ExitCode::from(1);
        }
        Err(e) => {
            eprintln!("Error: could not parse '{arg}' as float: {e}",
                arg = args[1]);
            return ExitCode::from(1);
        }
    };

    // ── PID constants (same defaults as gc-intelligent.sh's pid_calc) ────
    let setpoint = 20.0;        // target free space (%)
    let kp = 5.0;
    let ki = 0.5;
    let kd = 0.2;

    // measurement = disk usage percentage (0=empty, 100=full)
    // setpoint    = desired free percentage (20 = aim for 80% used)
    //
    // Error = setpoint − current_usage means:
    //   positive error → disk is UNDER full → we can be relaxed
    //   negative error → disk is OVER full → need aggression
    //
    // We use the *raw* continuous PID output (not ternary-quantized)
    // and map its magnitude onto the [0.5, 5.0] aggression range.

    let mut pid = TernaryPid::new(kp, ki, kd);
    let pid_output = pid.update_raw(setpoint, current_usage);

    // Map PID output to aggression [0.5, 5.0]
    //
    // pid_output = Kp × error + Ki × ∫error + Kd × d(error)/dt
    //   pid_output >> 0  → disk under-used (error > 0) → low aggression
    //   pid_output << 0  → disk over-used (error < 0)  → high aggression
    //
    // Because pid_output scales with |error| × Kp (5.0), a 10% deviation
    // already gives pid_output = 50. We divide by Kp to get back to a
    // meaningful deviation scale, then map linearly across [0, 80] deviation
    // to [0.5, 5.0].

    let deviation = pid_output.abs() / kp;           // deviation in percentage points
    let aggression = clamp(0.5 + deviation * 0.0625, 0.5, 5.0);
    // 0.0625 = (5.0 - 0.5) / 72  → crit threshold (88% usage, 72 pt deviation) → ~5.0

    println!("{aggression}");
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_lower() {
        assert!((clamp(-1.0, 0.5, 5.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn test_clamp_upper() {
        assert!((clamp(10.0, 0.5, 5.0) - 5.0).abs() < 1e-12);
    }

    #[test]
    fn test_clamp_middle() {
        assert!((clamp(2.5, 0.5, 5.0) - 2.5).abs() < 1e-12);
    }

    #[test]
    fn test_healthy_disk_low_aggression() {
        // Usage = 30% → free = 70% → moderate positive error
        let mut pid = TernaryPid::new(5.0, 0.5, 0.2);
        let out = pid.update_raw(20.0, 30.0);
        let deviation = out.abs() / 5.0;  // divide by Kp
        let aggression = clamp(0.5 + deviation * 0.0625, 0.5, 5.0);
        assert!(aggression >= 0.5);
        assert!(aggression <= 5.0);
        // 30% usage should produce moderate aggression (< 5.0)
        assert!(aggression < 5.0, "healthy disk should not saturate");
        // With 10% deviation from setpoint, expect around 0.5 + 10*0.0625 = 1.125
        assert!((aggression - 1.125).abs() < 0.1, "30% usage should give ~1.125 aggression, got {aggression}");
    }

    #[test]
    fn test_critical_disk_high_aggression() {
        // Usage = 90% → free = 10% → huge negative error (70% deviation)
        let mut pid = TernaryPid::new(5.0, 0.5, 0.2);
        let out = pid.update_raw(20.0, 90.0);
        let deviation = out.abs() / 5.0;
        let aggression = clamp(0.5 + deviation * 0.0625, 0.5, 5.0);
        // 70% deviation should reach max (72 pt = 5.0)
        assert!((aggression - 5.0).abs() < 0.001, "critical disk should saturate at 5.0, got {aggression}");
    }

    #[test]
    fn test_differentiation() {
        // 30% and 90% must produce different aggression values
        let mut pid1 = TernaryPid::new(5.0, 0.5, 0.2);
        let out1 = pid1.update_raw(20.0, 30.0);
        let dev1 = out1.abs() / 5.0;
        let agg1 = clamp(0.5 + dev1 * 0.0625, 0.5, 5.0);
        let mut pid2 = TernaryPid::new(5.0, 0.5, 0.2);
        let out2 = pid2.update_raw(20.0, 90.0);
        let dev2 = out2.abs() / 5.0;
        let agg2 = clamp(0.5 + dev2 * 0.0625, 0.5, 5.0);
        assert!(agg1 < agg2, "healthy disk ({agg1}) should have lower aggression than critical ({agg2})");
        assert!((agg1 - 1.125).abs() < 0.1, "30% usage should give ~1.125 aggression, got {agg1}");
    }
}
