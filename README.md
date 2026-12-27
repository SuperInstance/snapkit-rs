# snapkit-rs

Snapshot toolkit for Rust — capture, diff, merge, summarise, and check structured key-value state.

## Installation

```toml
[dependencies]
snapkit-rs = "0.2"
```

## Quick Start

```rust
use snapkit_rs::{Snapshot, MergeStrategy};
use std::collections::BTreeMap;

let data: BTreeMap<String, String> = vec![
    ("host".into(), "web-01".into()),
    ("cpu".into(), "82".into()),
    ("mem".into(), "4096".into()),
].into_iter().collect();

let snap = Snapshot::capture("baseline", data);
```

## Features

### Capture & Diff

```rust
let v1 = Snapshot::capture("v1", map(&[("x", "1"), ("y", "2")]));
let v2 = Snapshot::capture("v2", map(&[("x", "99"), ("z", "3")]));

let diff = v1.diff(&v2);
// diff.added    → ["z"]
// diff.removed  → ["y"]
// diff.changed  → [DiffEntry { key: "x", from: "1", to: "99" }]
```

### Restore (Patch)

```rust
let restored = v1.restore(&v2);
// merges v2 on top of v1; v1's unique keys are kept
```

### Merge with Conflict Detection

```rust
let a = Snapshot::capture("a", map(&[("x", "1"), ("y", "2")]));
let b = Snapshot::capture("b", map(&[("x", "10"), ("z", "3")]));

let (merged, conflicts) = a.merge(&b, MergeStrategy::KeepRight);
// conflicts → [MergeConflict { key: "x", left: "1", right: "10" }]
// merged keeps x="10" (right wins), y="2", z="3"
```

Three strategies: `KeepLeft`, `KeepRight`, `KeepBoth` (concatenates with `|`).

### Compress (Run-Length Encoding)

A summary of runs of equal values. The keys inside a run are not kept.

```rust
let snap = Snapshot::capture("s", map(&[("a", "X"), ("b", "X"), ("c", "X"), ("d", "Y")]));
let entries = snap.compress();
// [CompressedEntry { start: "a", end: "c", value: "X", count: 3 },
//  CompressedEntry { start: "d", end: "d", value: "Y", count: 1 }]
```

### Verify (Checksum Integrity)

The checksum catches accidental changes. It is not a cryptographic hash.

```rust
let snap = Snapshot::capture("s", map(&[("x", "1"), ("y", "2")]));
let checksum = snap.checksum();

// Later, verify nothing changed:
let result = snap.verify(checksum);
assert!(result.valid);
assert_eq!(result.keys_checked, 2);
```

## API Reference

| Type | Description |
|------|-------------|
| `Snapshot` | Key-value snapshot with label |
| `DiffResult` | Added/removed/changed fields between two snapshots |
| `MergeConflict` | A key where left and right disagree |
| `CompressedEntry` | RLE entry: key range + value + count |
| `VerifyResult` | Checksum validation: valid, expected, actual, keys checked |
| `MergeStrategy` | `KeepLeft` / `KeepRight` / `KeepBoth` |

## Running Tests

```bash
cargo test
```



## License

MIT
