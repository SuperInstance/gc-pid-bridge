# gc-pid-bridge — Rust PID controller for gc-intelligent.sh

A thin Rust binary that wraps [`ternary-pid`](https://github.com/SuperInstance/ternary-pid) 
for use by the host-level GC system, replacing the old bash `bc` PID implementation.

## The Isomorphism

This bridge is a concrete realization of the cross-domain synergy discovered between:

| System | Domain | Implementation |
|--------|--------|---------------|
| `gc-intelligent.sh` | Host disk management | Bash PID (replaced) |
| `ternary-pid` | Process control | Rust crate (now used here) |
| `gc-pid-bridge` | **Bridge** | This binary |

All three apply ternary decision theory to different domains. This bridge makes the 
connection operational.

## Usage

```bash
gc-pid-bridge --setpoint 20 --measurement 12 --kp 5.0 --ki 0.5 --kd 0.2 --deadband 1.0
```

Output (JSON):
```json
{"aggression":4.9,"measurement":12.0,"output":41.0,"setpoint":20.0,"ternary":1}
```

Fields:
- `aggression` — clamped to [0.5, 5.0], ready for GC eviction multiplier
- `ternary` — ternary action {-1, 0, +1} 
- `output` — raw PID output (unbounded)
- `setpoint`, `measurement` — echo-back for verification

## Installation

```bash
cargo install --git https://github.com/SuperInstance/gc-pid-bridge
```

Or build locally:
```bash
cd gc-pid-bridge && cargo build --release
sudo cp target/release/gc-pid-bridge /usr/local/bin/
```

## Integration

The bridge is auto-detected by `gc-intelligent.sh`. If installed, it's used instead 
of the bash `bc` fallback. No configuration needed.

## Calibration

Default constants (Kp=5.0, Ki=0.5, Kd=0.2) produce:
- ≤10% free → 5.0x aggression (max)
- 12% free → ≈4.9x (just below crit threshold)
- 16% free → ≈2.7x (moderate concern)
- 20% free → 0.5x (min — all good)

These can be overridden with `--kp`, `--ki`, `--kd` flags.

## Related

- [`ternary-pid`](https://github.com/SuperInstance/ternary-pid) — the underlying crate
- [`gc-intelligent.sh`](../scripts/gc-intelligent.sh) — host-level GC system
- [`CROSS_DOMAIN_SYNERGY.md`](./CROSS_DOMAIN_SYNERGY.md) — the theory behind the bridge
