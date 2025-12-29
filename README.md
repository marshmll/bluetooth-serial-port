# serial-port-bluetooth

A Rust library for communicating with Bluetooth devices through RFCOMM channels and Serial Port Profiles (SPP). This crate provides both blocking and asynchronous interfaces for Bluetooth socket operations.

**Platform Support:** Linux/BlueZ only

**Repository:** [GitHub](https://github.com/marshmll/serial-port-bluetooth)

## Table of Contents

- [Installation](#installation)
- [Features](#features)
- [Quick Start](#quick-start)
- [API Documentation](#api-documentation)
  - [Device Scanning](#device-scanning)
  - [Blocking I/O](#blocking-io)
  - [Async I/O with mio](#async-io-with-mio)
- [Examples](#examples)
- [Error Handling](#error-handling)
- [Requirements](#requirements)

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
serial-port-bluetooth = "0.6"
```

## Features

- **Device Scanning**: Discover Bluetooth devices in range with names and addresses
- **RFCOMM Connections**: Connect to devices via RFCOMM channels (SPP/Serial Port Profile)
- **Blocking I/O**: Simple synchronous read/write operations via `std::io::{Read, Write}`
- **Async I/O**: Non-blocking operations with [mio](https://github.com/tokio-rs/mio) event loop integration
- **Service Discovery Protocol (SDP)**: Automatic RFCOMM channel discovery
- **Cross-platform Error Handling**: Detailed error information from BlueZ
- **Type-safe API**: Rust's type system ensures safe Bluetooth operations

## Quick Start

### Scanning for Devices

```rust
use bluetooth_serial_port::scan_devices;

fn main() {
    // Discover Bluetooth devices in range
    match scan_devices() {
        Ok(devices) => {
            for device in devices {
                println!("{} ({})", device.name, device.addr);
            }
        }
        Err(e) => eprintln!("Scan failed: {}", e),
    }
}
```

### Blocking Connection and Communication

```rust
use bluetooth_serial_port::{BtSocket, BtProtocol};
use std::io::{Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a socket
    let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;

    // Connect to a device (address format: "XX:XX:XX:XX:XX:XX")
    let addr = "00:1A:7D:DA:71:13".parse()?;
    socket.connect(addr)?;

    // Read from the device
    let mut buffer = [0; 1024];
    let n = socket.read(&mut buffer)?;
    println!("Received: {:?}", &buffer[..n]);

    // Write to the device
    socket.write_all(b"Hello, Bluetooth!")?;

    Ok(())
}
```

### Async I/O with mio

For non-blocking operations using the [mio](https://github.com/tokio-rs/mio) event loop:

```rust
use bluetooth_serial_port::{BtSocket, BtProtocol, BtAsync};
use mio::{Poll, Token, Interest};
use mio::event::Source;
use std::io::{Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
    let addr = "00:1A:7D:DA:71:13".parse()?;

    // Start an async connection (returns immediately)
    let mut connection = socket.connect_async(addr);

    // Set up the event loop
    let mut poll = Poll::new()?;
    let mut events = mio::Events::with_capacity(128);

    loop {
        // Drive the connection forward
        match connection.advance()? {
            BtAsync::WaitFor(mut source, interest) => {
                // Register the source with the event loop
                poll.registry().register(&mut *source, Token(0), interest)?;

                // Wait for events
                poll.poll(&mut events, None)?;

                // Deregister after event is received
                poll.registry().deregister(&mut *source)?;
            }
            BtAsync::Done => {
                println!("Connected!");
                break;
            }
        }
    }

    // Now you can read/write
    let mut buffer = [0; 1024];
    let n = socket.read(&mut buffer)?;
    socket.write_all(&buffer[..n])?;

    Ok(())
}
```

## API Documentation

### Core Types

#### `BtSocket`

A Bluetooth socket for RFCOMM communication. Implements both `std::io::Read` and `std::io::Write`, as well as `mio::event::Source` for async I/O.

```rust
pub struct BtSocket { ... }

impl BtSocket {
    /// Creates a new unconnected socket
    pub fn new(protocol: BtProtocol) -> Result<BtSocket, BtError> { ... }

    /// Synchronously connects to a remote device via RFCOMM
    ///
    /// This function blocks until the connection is established or fails.
    /// The RFCOMM channel is discovered automatically via SDP.
    pub fn connect(&mut self, addr: BtAddr) -> Result<(), BtError> { ... }

    /// Initiates an asynchronous connection
    ///
    /// Returns immediately with a BtSocketConnect object that can be
    /// used with mio for non-blocking connection establishment.
    pub fn connect_async(&mut self, addr: BtAddr) -> BtSocketConnect { ... }
}

impl std::io::Read for BtSocket {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> { ... }
}

impl std::io::Write for BtSocket {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> { ... }
    fn flush(&mut self) -> std::io::Result<()> { ... }
}

impl mio::event::Source for BtSocket {
    fn register(&mut self, registry: &mio::Registry, token: mio::Token,
                interest: mio::Interest) -> std::io::Result<()> { ... }
    fn reregister(&mut self, registry: &mio::Registry, token: mio::Token,
                  interest: mio::Interest) -> std::io::Result<()> { ... }
    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> { ... }
}
```

#### `BtAddr`

A Bluetooth MAC address (6 bytes).

```rust
pub struct BtAddr(pub [u8; 6]);

impl BtAddr {
    /// Creates a null address (00:00:00:00:00:00)
    pub fn any() -> BtAddr { ... }

    /// Parses a string like "XX:XX:XX:XX:XX:XX"
    pub fn from_str(s: &str) -> Result<BtAddr, ()> { ... }
}

impl std::fmt::Display for BtAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { ... }
}
```

#### `BtDevice`

Information about a discovered Bluetooth device.

```rust
pub struct BtDevice {
    pub name: String,
    pub addr: BtAddr,
}
```

#### `BtProtocol`

The Bluetooth protocol to use.

```rust
pub enum BtProtocol {
    /// RFCOMM protocol (Serial Port Profile compatible)
    RFCOMM,
}
```

#### `BtError`

Error types returned by this library.

```rust
pub enum BtError {
    /// An unspecified error occurred
    Unknown,

    /// Unix errno with error code and description
    /// Variant: (errno_code, error_message)
    Errno(u32, String),

    /// A generic error with description
    Desc(String),
}

impl std::fmt::Display for BtError { ... }
impl std::error::Error for BtError { ... }
```

#### `BtAsync<'a>`

Represents the state of an asynchronous connection.

```rust
pub enum BtAsync<'a> {
    /// Waiting for an event on the given source with the specified interest
    /// The caller should register this with mio and poll until the interest is satisfied
    WaitFor(&'a mut dyn mio::event::Source, mio::Interest),

    /// Connection is complete
    Done,
}
```

### Device Scanning

#### `scan_devices()`

Discovers Bluetooth devices in range. **This function blocks for several seconds.**

```rust
pub fn scan_devices() -> Result<Vec<BtDevice>, BtError> { ... }
```

**Example:**

```rust
use bluetooth_serial_port::scan_devices;

let devices = scan_devices()?;
for device in devices {
    println!("Found: {} ({})", device.name, device.addr);
}
```

### Blocking I/O

Once connected, `BtSocket` implements the standard library traits:

```rust
// Read from socket
let mut buffer = [0u8; 1024];
let bytes_read = socket.read(&mut buffer)?;

// Write to socket
socket.write_all(b"data")?;
socket.flush()?;
```

### Async I/O with mio

The async interface uses mio's `event::Source` trait for integration with event loops:

```rust
use mio::{Poll, Token, Interest};

let mut poll = Poll::new()?;
let mut events = mio::Events::with_capacity(128);

// Register the socket
poll.registry().register(&mut socket, Token(0), Interest::READABLE)?;

// Wait for events
poll.poll(&mut events, None)?;

// Handle events
for event in events.iter() {
    if event.token() == Token(0) {
        if event.is_readable() {
            let mut buf = [0; 1024];
            let n = socket.read(&mut buf)?;
            println!("Read {} bytes", n);
        }
    }
}

// Deregister when done
poll.registry().deregister(&mut socket)?;
```

## Examples

See the [examples directory](examples/) for complete working examples:

- [Blocking communication](examples/example.rs) - Simple example showing how to connect and communicate with a device

## Error Handling

This library returns `Result<T, BtError>` for fallible operations. Always handle errors appropriately:

```rust
match socket.connect(addr) {
    Ok(_) => println!("Connected!"),
    Err(BtError::Errno(errno, msg)) => eprintln!("Errno {}: {}", errno, msg),
    Err(BtError::Desc(msg)) => eprintln!("Error: {}", msg),
    Err(BtError::Unknown) => eprintln!("Unknown error"),
}
```

## Requirements

- **OS:** Linux with BlueZ Bluetooth stack
- **Rust:** 1.56+ (2021 edition or later recommended)
- **Dependencies:**
  - `mio` 1.1+ - Event loop support
  - `nix` 0.30+ - Unix system calls
  - `libc` 0.2+ - C library bindings

## Building from Source

```bash
git clone https://github.com/marshmll/serial-port-bluetooth
cd serial-port-bluetooth
cargo build --release
```

## Testing

Run the included test suite:

```bash
# Run all tests
cargo test

# Run tests without hardware (for CI/CD)
cargo test --features test_without_hardware
```

## License

MIT License - See [LICENSE](LICENSE) file for details

## Contributing

Contributions are welcome! Please feel free to submit issues or pull requests.
