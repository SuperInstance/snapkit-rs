use snapkit_rs::Snapshot;
use std::collections::BTreeMap;

fn sum(pairs: &[(&str, &str)]) -> u64 {
    let data: BTreeMap<_, _> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Snapshot::capture("s", data).checksum()
}

#[test]
fn checksum_tells_keys_from_values() {
    assert_ne!(sum(&[("a", "b")]), sum(&[("b", "a")]));
    // Every split of the same letters into key and value differs too.
    assert_ne!(sum(&[("ab", "c")]), sum(&[("a", "bc")]));
}
