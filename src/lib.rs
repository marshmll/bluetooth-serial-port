//! A Rust library for communicating with Bluetooth devices over RFCOMM channels.
//!
//! This library provides an interface to establish connections with Bluetooth devices using the
//! Serial Port Profile (SPP) over RFCOMM channels. It supports both synchronous blocking I/O
//! and asynchronous non-blocking I/O through integration with the `mio` event loop library.
//!
//! # Features
//!
//! - **Synchronous I/O**: Simple blocking read/write operations via `std::io::{Read, Write}`
//! - **Asynchronous I/O**: Non-blocking operations via `mio::event::Source` trait
//! - **Device Discovery**: Scan for nearby Bluetooth devices
//! - **Cross-platform**: Linux and Windows support (Linux fully implemented, Windows stubbed)
//!
//! # Thread Safety
//!
//! - `BtSocket` is not `Send` or `Sync` due to platform-specific file descriptor ownership
//! - Use one socket per thread or wrap in a mutex if sharing across threads
//! - `BtAddr`, `BtDevice`, and `BtProtocol` are `Send + Sync` and safe for concurrent access
//! - Device scanning (`scan_devices`) performs hardware I/O and should be called from a dedicated task
//!
//! # Quick Start
//!
//! ## Synchronous Connection
//!
//! ```ignore
//! use serial_port_bluetooth::{BtSocket, BtAddr, BtProtocol};
//! use std::io::{Read, Write};
//!
//! // Create a socket
//! let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
//!
//! // Connect to a device (this blocks)
//! let addr = BtAddr([0x00, 0x1A, 0x7D, 0xDA, 0x71, 0x13]);
//! socket.connect(addr)?;
//!
//! // Read and write data
//! let mut buf = [0u8; 256];
//! let n = socket.read(&mut buf)?;
//! socket.write_all(&buf[..n])?;
//! ```
//!
//! ## Asynchronous Connection with mio
//!
//! ```ignore
//! use serial_port_bluetooth::{BtSocket, BtAddr, BtProtocol, BtAsync};
//! use mio::Poll;
//!
//! let mut poll = Poll::new()?;
//! let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
//!
//! let addr = BtAddr([0x00, 0x1A, 0x7D, 0xDA, 0x71, 0x13]);
//! let mut connect = socket.connect_async(addr);
//!
//! loop {
//!     match connect.advance()? {
//!         BtAsync::Done => break,
//!         BtAsync::WaitFor(source, interest) => {
//!             poll.registry().register(source, mio::Token(0), interest)?;
//!             // Poll and handle events...
//!         }
//!     }
//! }
//! ```
#![deny(
    missing_docs,
    missing_debug_implementations,
    missing_copy_implementations,
    trivial_casts,
    trivial_numeric_casts,
    unstable_features,
    unused_import_braces,
    unused_qualifications
)]

#[allow(unused_imports)] // depending on target, this might be unused
#[macro_use]
extern crate enum_primitive;

extern crate libc;
extern crate mio;
extern crate nix;

mod bluetooth;
pub use bluetooth::*;

// ////////////////////////////////////
// Linux implementation of functions
#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "windows")]
#[allow(unused_variables)] // TODO: remove warnings
mod windows;

mod platform {

    #[cfg(target_os = "linux")]
    pub use crate::linux::*;

    #[cfg(target_os = "windows")]
    pub use crate::windows::*;
}
