# Changelog

All notable changes to the `serial-port-bluetooth` project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.6.2] - Current Release

- Fixed docs and examples

## [0.6.1]

### Added

- **Trait implementations for `BtAddr`**:
  - Implemented `std::str::FromStr` trait for parsing MAC addresses from strings (replaces manual `from_str()` method)
  - Implemented `std::fmt::Display` trait for formatting MAC addresses (replaces `to_string()` method)
  - Added `Hash` derive for use in hash-based collections
  - Added `Ord` and `PartialOrd` derives for ordering MAC addresses

- **Trait implementations for `BtDevice`**:
  - Implemented `std::fmt::Display` for displaying device names and addresses in the format "Name (XX:XX:XX:XX:XX:XX)"

- **Trait implementations for `BtProtocol`**:
  - Added `Eq`, `PartialEq`, and `Hash` derives for complete comparison and hashing support

- **Trait implementations for `BtAsync`**:
  - Implemented `std::fmt::Debug` manually to properly handle trait object debugging
  - Removed `#[allow(missing_debug_implementations)]` attribute

- **Documentation improvements**:
  - Added comprehensive examples to all public items using `#[doc(example)]`
  - Added rustdoc examples using `no_run` for socket operations
  - Added thread-safety documentation explaining that `BtSocket` is not `Send`/`Sync`
  - Added detailed error documentation with examples
  - Added failure mode documentation to `BtSocketConnect::advance()`
  - Improved crate-level documentation with thread safety section

- **Cargo.toml metadata**:
  - Added `homepage` field pointing to the GitHub repository
  - Added `documentation` field pointing to docs.rs
  - Added `categories` field with "hardware-support" and "network-programming"
  - Added optional `serde` feature for serialization support of types

### Changed

- **API consistency**:
  - `BtAddr::from_str()` now uses standard `std::str::FromStr` trait (use `.parse()` instead of manual `from_str()`)
  - `BtAddr::to_string()` now uses standard `std::fmt::Display` trait (use `.to_string()` instead of custom method)

### Improved

- Better alignment with [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- Enhanced debuggability with complete `Debug` implementations
- Better error handling documentation with specific failure modes

## [0.6.0]

### Features

- Synchronous and asynchronous Bluetooth socket operations
- Device discovery via `scan_devices()`
- RFCOMM channel support with Service Discovery Protocol (SDP)
- Integration with `mio` event loop for non-blocking I/O
- Blocking I/O via `std::io::{Read, Write}` traits

### Platform Support

- **Linux**: Full implementation using BlueZ stack
- **Windows**: Stubbed implementation

---

## Migration Guide from Previous Versions

### 0.5.x → 0.6.x+ (with improvements)

If you were using `BtAddr::from_str()` or `BtAddr::to_string()`:

**Before:**
```rust
let addr = BtAddr::from_str("00:1A:7D:DA:71:13")?;
let address_str = addr.to_string();
```

**After:**
```rust
use std::str::FromStr;

let addr = BtAddr::from_str("00:1A:7D:DA:71:13")?;
// Or use the `.parse()` convenience method
let addr = "00:1A:7D:DA:71:13".parse()?;

let address_str = addr.to_string();  // Still works!
```

The `.to_string()` method still exists via the `Display` trait and is fully backward compatible.

---

## Planned Features

- [ ] Windows implementation
- [ ] Additional Bluetooth profiles beyond RFCOMM
- [ ] Connection pooling utilities
- [ ] Improved error types with `thiserror` or `anyhow`
- [ ] Performance optimizations for high-throughput scenarios

---

## How to Contribute

Issues and pull requests are welcome! Please ensure:
- All public items have documentation
- Examples are provided in rustdoc comments
- Changes follow the Rust API Guidelines
- Tests pass with `cargo test`
