# Golden Snapshots

Committed deterministic snapshots used by `golden_snapshot_regression` in
`src/sim.rs`.

## Generating / updating

Run from the repository root:

```bash
REGENERATE_GOLDEN=1 cargo test golden_snapshot_regression -- --nocapture
```

Then review the generated `.ron` files and commit them. CI will compare future
runs against these files, so any intentional change that shifts seed-based
outcomes must be accompanied by an updated golden snapshot.
