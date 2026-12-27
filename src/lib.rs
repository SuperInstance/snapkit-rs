//! snapkit-rs: Snapshot toolkit for capturing, diffing, merging, compressing, and verifying state.

use std::collections::BTreeMap;

/// A snapshot of key-value state at a point in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub label: String,
    pub data: BTreeMap<String, String>,
}

impl Snapshot {
    /// Capture a new snapshot with the given label and key-value pairs.
    pub fn capture(label: &str, data: BTreeMap<String, String>) -> Self {
        Self {
            label: label.to_string(),
            data,
        }
    }

    /// Diff this snapshot against another, returning keys that were added,
    /// removed, or changed.
    pub fn diff(&self, other: &Snapshot) -> DiffResult {
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut changed = Vec::new();

        for (key, val) in &self.data {
            match other.data.get(key) {
                None => removed.push(key.clone()),
                Some(other_val) if val != other_val => {
                    changed.push(DiffEntry {
                        key: key.clone(),
                        from: val.clone(),
                        to: other_val.clone(),
                    });
                }
                _ => {}
            }
        }

        for key in other.data.keys() {
            if !self.data.contains_key(key) {
                added.push(key.clone());
            }
        }

        DiffResult {
            from_label: self.label.clone(),
            to_label: other.label.clone(),
            added,
            removed,
            changed,
        }
    }

    /// Produce a restored snapshot by applying `other`'s values on top of
    /// this snapshot, keeping any keys only in `self`.
    /// `patch` laid over `self`. Keys that only `self` has are kept.
    pub fn restore(&self, patch: &Snapshot) -> Snapshot {
        let mut merged = self.data.clone();
        for (k, v) in &patch.data {
            merged.insert(k.clone(), v.clone());
        }
        Snapshot {
            label: format!("{}+{}", self.label, patch.label),
            data: merged,
        }
    }

    /// Merge two snapshots. On conflicting keys, `conflict_resolution` decides
    /// which value wins. Returns the merged snapshot and a list of conflicts.
    pub fn merge(
        &self,
        other: &Snapshot,
        conflict_resolution: MergeStrategy,
    ) -> (Snapshot, Vec<MergeConflict>) {
        let mut merged = self.data.clone();
        let mut conflicts = Vec::new();

        for (key, val) in &other.data {
            if let Some(existing) = merged.get(key) {
                if existing != val {
                    conflicts.push(MergeConflict {
                        key: key.clone(),
                        left: existing.clone(),
                        right: val.clone(),
                    });
                    match conflict_resolution {
                        MergeStrategy::KeepLeft => { /* already in merged */ }
                        MergeStrategy::KeepRight => {
                            merged.insert(key.clone(), val.clone());
                        }
                        MergeStrategy::KeepBoth => {
                            let combined = format!("{}|{}", existing, val);
                            merged.insert(key.clone(), combined);
                        }
                    }
                }
            } else {
                merged.insert(key.clone(), val.clone());
            }
        }

        (
            Snapshot {
                label: format!("{}+{}", self.label, other.label),
                data: merged,
            },
            conflicts,
        )
    }

    /// Compress a snapshot using run-length encoding for values.
    /// Consecutive keys that share the same value are grouped into ranges.
    /// Returns a vector of compressed entries.
    /// Runs of equal values in key order. A summary: the keys inside a run are
    /// not kept, so it cannot be turned back into a snapshot.
    pub fn compress(&self) -> Vec<CompressedEntry> {
        let mut entries: Vec<CompressedEntry> = Vec::new();
        for (key, value) in &self.data {
            match entries.last_mut() {
                Some(run) if run.value == *value => {
                    run.end_key.clone_from(key);
                    run.count += 1;
                }
                _ => entries.push(CompressedEntry {
                    start_key: key.clone(),
                    end_key: key.clone(),
                    value: value.clone(),
                    count: 1,
                }),
            }
        }
        entries
    }

    /// A 64-bit FNV-1a hash of the data (not of the label). It catches
    /// accidental changes; it is not proof against someone forging a match.
    pub fn checksum(&self) -> u64 {
        // Each string is preceded by its length, so that moving text between a
        // key and a value changes the input.
        let mut hash: u64 = 0xcbf29ce484222325;
        for text in self.data.iter().flat_map(|(k, v)| [k, v]) {
            let length = (text.len() as u64).to_le_bytes();
            for byte in length.iter().chain(text.as_bytes()) {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        hash
    }

    pub fn verify(&self, expected_checksum: u64) -> VerifyResult {
        let actual = self.checksum();
        VerifyResult {
            valid: actual == expected_checksum,
            expected: expected_checksum,
            actual,
            keys_checked: self.data.len(),
        }
    }
}

/// FNV-1a hash for a string.
// ---- Types ----

#[derive(Debug, Clone, PartialEq)]
pub struct DiffEntry {
    pub key: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffResult {
    pub from_label: String,
    pub to_label: String,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<DiffEntry>,
}

impl DiffResult {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// Strategy for resolving merge conflicts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MergeStrategy {
    /// Keep the value from the left (self) snapshot.
    KeepLeft,
    /// Keep the value from the right (other) snapshot.
    KeepRight,
    /// Concatenate both values with `|` separator.
    KeepBoth,
}

/// A conflict detected during merge.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeConflict {
    pub key: String,
    pub left: String,
    pub right: String,
}

/// A compressed entry from run-length encoding.
#[derive(Debug, Clone, PartialEq)]
pub struct CompressedEntry {
    pub start_key: String,
    pub end_key: String,
    pub value: String,
    pub count: usize,
}

/// Result of verifying a snapshot's checksum.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifyResult {
    pub valid: bool,
    pub expected: u64,
    pub actual: u64,
    pub keys_checked: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    // ---- Original tests ----

    #[test]
    fn capture_creates_snapshot() {
        let snap = Snapshot::capture("initial", map(&[("x", "1"), ("y", "2")]));
        assert_eq!(snap.label, "initial");
        assert_eq!(snap.data.get("x").unwrap(), "1");
    }

    #[test]
    fn diff_detects_no_changes() {
        let a = Snapshot::capture("a", map(&[("x", "1")]));
        let b = Snapshot::capture("b", map(&[("x", "1")]));
        assert!(a.diff(&b).is_empty());
    }

    #[test]
    fn diff_detects_added_removed_changed() {
        let a = Snapshot::capture("v1", map(&[("x", "1"), ("y", "2")]));
        let b = Snapshot::capture("v2", map(&[("x", "99"), ("z", "3")]));

        let d = a.diff(&b);
        assert_eq!(d.added, vec!["z".to_string()]);
        assert_eq!(d.removed, vec!["y".to_string()]);
        assert_eq!(d.changed.len(), 1);
        assert_eq!(d.changed[0].key, "x");
        assert_eq!(d.changed[0].from, "1");
        assert_eq!(d.changed[0].to, "99");
    }

    #[test]
    fn restore_merges_snapshots() {
        let base = Snapshot::capture("base", map(&[("x", "1"), ("y", "2")]));
        let patch = Snapshot::capture("patch", map(&[("y", "99"), ("z", "3")]));

        let restored = base.restore(&patch);
        assert_eq!(restored.data.get("x").unwrap(), "1");
        assert_eq!(restored.data.get("y").unwrap(), "99");
        assert_eq!(restored.data.get("z").unwrap(), "3");
        assert_eq!(restored.label, "base+patch");
    }

    // ---- Merge tests ----

    #[test]
    fn merge_no_conflicts() {
        let a = Snapshot::capture("a", map(&[("x", "1")]));
        let b = Snapshot::capture("b", map(&[("y", "2")]));
        let (merged, conflicts) = a.merge(&b, MergeStrategy::KeepLeft);
        assert!(conflicts.is_empty());
        assert_eq!(merged.data.get("x").unwrap(), "1");
        assert_eq!(merged.data.get("y").unwrap(), "2");
    }

    #[test]
    fn merge_conflict_keep_left() {
        let a = Snapshot::capture("a", map(&[("x", "1")]));
        let b = Snapshot::capture("b", map(&[("x", "2")]));
        let (merged, conflicts) = a.merge(&b, MergeStrategy::KeepLeft);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].key, "x");
        assert_eq!(merged.data.get("x").unwrap(), "1");
    }

    #[test]
    fn merge_conflict_keep_right() {
        let a = Snapshot::capture("a", map(&[("x", "1")]));
        let b = Snapshot::capture("b", map(&[("x", "2")]));
        let (merged, conflicts) = a.merge(&b, MergeStrategy::KeepRight);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(merged.data.get("x").unwrap(), "2");
    }

    #[test]
    fn merge_conflict_keep_both() {
        let a = Snapshot::capture("a", map(&[("x", "1")]));
        let b = Snapshot::capture("b", map(&[("x", "2")]));
        let (merged, _conflicts) = a.merge(&b, MergeStrategy::KeepBoth);
        assert_eq!(merged.data.get("x").unwrap(), "1|2");
    }

    #[test]
    fn merge_multiple_conflicts() {
        let a = Snapshot::capture("a", map(&[("x", "1"), ("y", "2"), ("z", "3")]));
        let b = Snapshot::capture("b", map(&[("x", "10"), ("y", "20"), ("w", "4")]));
        let (_, conflicts) = a.merge(&b, MergeStrategy::KeepRight);
        assert_eq!(conflicts.len(), 2);
        let conflict_keys: Vec<&str> = conflicts.iter().map(|c| c.key.as_str()).collect();
        assert!(conflict_keys.contains(&"x"));
        assert!(conflict_keys.contains(&"y"));
    }

    // ---- Compress tests ----

    #[test]
    fn compress_empty_snapshot() {
        let snap = Snapshot::capture("empty", BTreeMap::new());
        assert!(snap.compress().is_empty());
    }

    #[test]
    fn compress_single_entry() {
        let snap = Snapshot::capture("s", map(&[("a", "1")]));
        let entries = snap.compress();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "1");
        assert_eq!(entries[0].start_key, "a");
        assert_eq!(entries[0].end_key, "a");
        assert_eq!(entries[0].count, 1);
    }

    #[test]
    fn compress_run_length_encoding() {
        let snap = Snapshot::capture("s", map(&[("a", "X"), ("b", "X"), ("c", "X"), ("d", "Y")]));
        let entries = snap.compress();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].value, "X");
        assert_eq!(entries[0].count, 3);
        assert_eq!(entries[0].start_key, "a");
        assert_eq!(entries[0].end_key, "c");
        assert_eq!(entries[1].value, "Y");
        assert_eq!(entries[1].count, 1);
    }

    #[test]
    fn compress_all_same_value() {
        let snap = Snapshot::capture("s", map(&[("a", "Z"), ("b", "Z"), ("c", "Z")]));
        let entries = snap.compress();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "Z");
        assert_eq!(entries[0].count, 3);
    }

    #[test]
    fn compress_all_different_values() {
        let snap = Snapshot::capture("s", map(&[("a", "1"), ("b", "2"), ("c", "3")]));
        let entries = snap.compress();
        assert_eq!(entries.len(), 3);
        for e in &entries {
            assert_eq!(e.count, 1);
        }
    }

    // ---- Verify / Checksum tests ----

    #[test]
    fn checksum_deterministic() {
        let snap = Snapshot::capture("s", map(&[("x", "1"), ("y", "2")]));
        assert_eq!(snap.checksum(), snap.checksum());
    }

    #[test]
    fn verify_success() {
        let snap = Snapshot::capture("s", map(&[("x", "1"), ("y", "2")]));
        let cs = snap.checksum();
        let result = snap.verify(cs);
        assert!(result.valid);
        assert_eq!(result.keys_checked, 2);
    }

    #[test]
    fn verify_failure() {
        let snap = Snapshot::capture("s", map(&[("x", "1")]));
        let result = snap.verify(0);
        assert!(!result.valid);
    }

    #[test]
    fn checksum_changes_with_data() {
        let a = Snapshot::capture("a", map(&[("x", "1")]));
        let b = Snapshot::capture("b", map(&[("x", "2")]));
        assert_ne!(a.checksum(), b.checksum());
    }

    #[test]
    fn verify_empty_snapshot() {
        let snap = Snapshot::capture("empty", BTreeMap::new());
        let cs = snap.checksum();
        let result = snap.verify(cs);
        assert!(result.valid);
        assert_eq!(result.keys_checked, 0);
    }
}
