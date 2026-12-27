# Changelog

## 0.2.0

- `checksum` gives different values for `{a: b}` and `{b: a}`. Checksums saved with 0.1.0 do not match.
- `compress` is linear in the number of keys.
