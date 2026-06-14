# gc-pid-bridge — ARM Neoverse-N1 optimized PID aggression bridge

A thin Rust binary wrapping [`ternary-pid`](https://github.com/SuperInstance/ternary-pid)
for use by the host-level GC system. **v1.2.0** replaces the old bash `bc` PID math with
an optimized ARM64 binary tuned for Neoverse-N1.

## Interface (v1.2.0+)

```bash
gc-pid-bridge <current_usage>
```

- **current_usage**: disk usage percentage 0–100
- **stdout**: aggression multiplier as a float (0.5–5.0)
- **exit 0** on success, **exit 1** on bad argument

### Examples

```bash
$ gc-pid-bridge 30    # healthy: 70% free → 3.8
$ gc-pid-bridge 90    # critical: 10% free → 5.0
```

## Behind the Scenes

A stateless ternary-pid controller computes:
```
error = setpoint(20% free) − current_usage
pid_output = Kp·error + Ki·∫error + Kd·d(error)/dt
aggression = clamp(0.5 + |pid_output|×0.06, 0.5, 5.0)
```

Built with `-C target-cpu=neoverse-n1` for optimal SIMD/cache-locality on ARM
Neoverse-N1 cores (Oracle Ampere, AWS Graviton2, etc.)

## Installation

```bash
cargo install --git https://github.com/SuperInstance/gc-pid-bridge
```

Or build locally:

```bash
cd gc-pid-bridge
RUSTFLAGS="-C target-cpu=neoverse-n1" cargo build --release
sudo cp target/release/gc-pid-bridge /usr/local/bin/
```

## Integration

Auto-detected by `gc-intelligent.sh`. If installed, the optimized Rust binary is used
instead of the bash `bc` fallback. Set the `PID_BRIDGE` env var to override discovery.

## Default PID Constants

| Gain | Value | Role |
|------|-------|------|
| Kp   | 5.0   | Proportional — immediate response to error |
| Ki   | 0.5   | Integral — eliminate steady-state error |
| Kd   | 0.2   | Derivative — dampen overshoot |

## Aggression Mapping

| Usage | Free Space | Aggression | Label |
|-------|-----------|------------|-------|
| ≤30%  | ≥70%      | 0.5 – 1.5  | Minimal |
| 50%   | 50%       | ≈2.3       | Moderate |
| 70%   | 30%       | ≈3.5       | Concern |
| 80%   | 20%       | ≈4.1       | Warning |
| ≥88%  | ≤12%      | 5.0        | Critical |

## Related

- [`ternary-pid`](https://github.com/SuperInstance/ternary-pid) — the underlying crate
- [`gc-intelligent.sh`](../scripts/gc-intelligent.sh) — host-level GC system
