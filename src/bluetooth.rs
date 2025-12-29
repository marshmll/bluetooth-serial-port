use mio::{self, Interest, event::Source};
use std;
use std::io::{Read, Write};
use std::result::Result;
use std::str;

use crate::platform;

/// A Bluetooth RFCOMM socket for Serial Port Profile (SPP) communication.
///
/// This socket type supports both synchronous and asynchronous I/O.
/// It implements `std::io::{Read, Write}` for blocking operations and
/// `mio::event::Source` for non-blocking event-driven operations.
///
/// # Thread Safety
///
/// This type is **not** `Send` or `Sync` due to platform-specific file descriptor ownership.
/// Each socket is tied to the thread that created it. If you need to share a socket across
/// threads, wrap it in a `std::sync::Mutex` or use thread-local storage.
///
/// # Examples
///
/// ```no_run
/// use serial_port_bluetooth::{BtSocket, BtProtocol};
/// use std::io::{Read, Write};
///
/// let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
/// let addr = "00:1A:7D:DA:71:13".parse()?;
/// socket.connect(addr)?;
///
/// let mut buffer = [0; 128];
/// let n = socket.read(&mut buffer)?;
/// socket.write_all(b"Hello")?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct BtSocket(platform::BtSocket);

impl BtSocket {
    /// Creates a new unconnected Bluetooth socket.
    ///
    /// # Arguments
    /// * `protocol` - The Bluetooth protocol to use (currently only `BtProtocol::RFCOMM`)
    ///
    /// # Returns
    /// A new `BtSocket` that must be connected before use.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use serial_port_bluetooth::{BtSocket, BtProtocol};
    ///
    /// let socket = BtSocket::new(BtProtocol::RFCOMM)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(protocol: BtProtocol) -> Result<BtSocket, BtError> {
        Ok(From::from(platform::BtSocket::new(protocol)?))
    }

    /// Synchronously connects to a remote Bluetooth device.
    ///
    /// This is a blocking operation that establishes an RFCOMM connection to the specified
    /// device address. The RFCOMM channel is determined automatically using SDP (Service
    /// Discovery Protocol).
    ///
    /// # Arguments
    /// * `addr` - The MAC address of the device to connect to
    ///
    /// # Blocking
    /// This function blocks for several seconds while discovering services and establishing
    /// the connection. For non-blocking operation, use `connect_async()` with a mio event loop.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use serial_port_bluetooth::{BtSocket, BtProtocol};
    /// use std::str::FromStr;
    ///
    /// let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
    /// let addr = "00:1A:7D:DA:71:13".parse()?;
    /// socket.connect(addr)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn connect(&mut self, addr: BtAddr) -> Result<(), BtError> {
        // Create temporary `mio` event loop
        let mut evtloop = mio::Poll::new().map_err(|e| BtError::Desc(format!("Failed to create poll: {}", e)))?;
        let token = mio::Token(0);
        let mut events = mio::Events::with_capacity(2);

        // Request a socket connection
        let mut connect = self.0.connect(addr);

        loop {
            match connect.advance()? {
                BtAsync::WaitFor(evented, interest) => {
                    let mut event_received = false;
                    while !event_received {
                        // Register this, single, event source
                        evtloop
                            .registry()
                            .register(&mut *evented, token, interest)
                            .map_err(|e| BtError::Desc(format!("Failed to register: {}", e)))?;

                        // Wait for it to transition to the requested state
                        evtloop
                            .poll(&mut events, None)
                            .map_err(|e| BtError::Desc(format!("Poll failed: {}", e)))?;

                        for event in events.iter() {
                            if event.token() == token {
                                event_received = true;
                                evtloop
                                    .registry()
                                    .deregister(&mut *evented)
                                    .map_err(|e| BtError::Desc(format!("Failed to deregister: {}", e)))?;
                            }
                        }
                    }
                }

                BtAsync::Done => {
                    return Ok(());
                }
            }
        }
    }

    /// Initiates an asynchronous (non-blocking) connection to a remote Bluetooth device.
    ///
    /// This function returns immediately and begins the connection process. The actual
    /// connection state must be monitored by repeatedly calling `advance()` on the returned
    /// `BtSocketConnect` object within a mio event loop.
    ///
    /// The RFCOMM channel is discovered automatically using SDP.
    ///
    /// # Arguments
    /// * `addr` - The MAC address of the device to connect to
    ///
    /// # Returns
    /// A `BtSocketConnect` object that manages the connection process
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use serial_port_bluetooth::{BtSocket, BtProtocol, BtAsync};
    /// use mio::{Poll, Token, Interest};
    /// use std::str::FromStr;
    ///
    /// let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
    /// let addr = "00:1A:7D:DA:71:13".parse()?;
    /// let mut connect = socket.connect_async(addr);
    /// let mut poll = Poll::new()?;
    ///
    /// loop {
    ///     match connect.advance()? {
    ///         BtAsync::Done => break,
    ///         BtAsync::WaitFor(source, interest) => {
    ///             poll.registry().register(source, Token(0), interest)?;
    ///         }
    ///     }
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn connect_async(&'_ mut self, addr: BtAddr) -> BtSocketConnect<'_> {
        BtSocketConnect(self.0.connect(addr))
    }
}

impl From<platform::BtSocket> for BtSocket {
    fn from(socket: platform::BtSocket) -> BtSocket {
        BtSocket(socket)
    }
}

impl Source for BtSocket {
    fn register(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        self.0.register(registry, token, interest)
    }

    fn reregister(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        self.0.reregister(registry, token, interest)
    }

    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> {
        self.0.deregister(registry)
    }
}

impl Read for BtSocket {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for BtSocket {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// Represents the state of an asynchronous connection process.
///
/// This enum is returned by `BtSocketConnect::advance()` and indicates what action the
/// caller should take to progress the connection establishment.
///
/// # Examples
///
/// ```ignore
/// use serial_port_bluetooth::BtAsync;
///
/// // Pattern match on the result of advance()
/// match connect.advance()? {
///     BtAsync::WaitFor(source, interest) => {
///         // Register the source with mio
///         poll.registry().register(source, token, interest)?;
///     }
///     BtAsync::Done => {
///         // Connection is complete
///         break;
///     }
/// }
/// ```
pub enum BtAsync<'a> {
    /// The socket needs to be monitored for a specific event.
    ///
    /// Register the provided event source with a mio `Poll` instance, waiting for the
    /// specified `Interest`. Once the event occurs, call `advance()` again to continue.
    ///
    /// # Fields
    /// * `&'a mut dyn Source` - The event source to register with mio
    /// * `Interest` - The type of event to wait for (READABLE or WRITABLE)
    WaitFor(&'a mut dyn Source, Interest),

    /// The connection process has completed successfully.
    ///
    /// The socket is now connected and ready for reading and writing.
    Done,
}

impl<'a> std::fmt::Debug for BtAsync<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            BtAsync::WaitFor(_, interest) => f.debug_tuple("WaitFor").field(&"<trait object Source>").field(interest).finish(),
            BtAsync::Done => f.debug_tuple("Done").finish(),
        }
    }
}

/// Manages an asynchronous Bluetooth connection process.
///
/// This type is returned by `BtSocket::connect_async()` and encapsulates the state machine
/// for connecting to a remote device without blocking.
#[derive(Debug)]
pub struct BtSocketConnect<'a>(platform::BtSocketConnect<'a>);

impl<'a> BtSocketConnect<'a> {
    /// Advances the connection process to the next state.
    ///
    /// Call this method repeatedly in a loop to drive the asynchronous connection process.
    /// It returns `BtAsync::WaitFor` when you need to wait for I/O events, which you should
    /// register with a mio event loop. When it returns `BtAsync::Done`, the connection is
    /// complete and the socket is ready for use.
    ///
    /// # Errors
    ///
    /// Returns a `BtError` if the connection fails, such as:
    /// - Device not found or unreachable
    /// - Service discovery fails
    /// - Connection timeout
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use serial_port_bluetooth::{BtAsync, BtSocketConnect};
    /// # let mut connect: BtSocketConnect = todo!();
    /// match connect.advance()? {
    ///     BtAsync::Done => println!("Connected!"),
    ///     BtAsync::WaitFor(_, _) => println!("Waiting for socket..."),
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn advance(&mut self) -> Result<BtAsync<'_>, BtError> {
        self.0.advance()
    }
}

/// Scans for Bluetooth devices in range.
///
/// Performs a device inquiry to discover nearby Bluetooth devices. Returns information
/// about each discovered device including its name and MAC address.
///
/// # Blocking
/// This function blocks for several seconds while scanning. The exact duration depends on
/// the Bluetooth stack but is typically 8-10 seconds.
///
/// # Examples
///
/// ```no_run
/// use serial_port_bluetooth::scan_devices;
///
/// let devices = scan_devices()?;
/// for device in devices {
///     println!("{} - {}", device.name, device.addr);
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn scan_devices() -> Result<Vec<BtDevice>, BtError> {
    platform::scan_devices()
}

/// Errors that can occur when using the Bluetooth library.
///
/// This enum represents all possible error conditions that can arise from Bluetooth operations,
/// including connection failures, I/O errors, and system-level errors from BlueZ.
///
/// # Examples
///
/// ```
/// use serial_port_bluetooth::BtError;
///
/// let err = BtError::Desc("Connection failed".to_string());
/// eprintln!("Error: {}", err);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtError {
    /// An unknown error occurred with no additional information.
    Unknown,

    /// A Unix system error occurred.
    ///
    /// Contains the errno value and a human-readable message from the BlueZ stack.
    /// The first field is the errno code, the second is the error description.
    Errno(u32, String),

    /// A descriptive error message for higher-level errors.
    Desc(String),
}

impl std::fmt::Display for BtError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            BtError::Unknown => write!(f, "Unknown Bluetooth Error"),
            BtError::Errno(_, message) => write!(f, "{}", message),
            BtError::Desc(message) => write!(f, "{}", message),
        }
    }
}

impl std::error::Error for BtError {
    fn description(&self) -> &str {
        match self {
            &BtError::Unknown => "Unknown Bluetooth Error",
            &BtError::Errno(_, ref message) => message.as_str(),
            &BtError::Desc(ref message) => message.as_str(),
        }
    }
}

/// A Bluetooth MAC address (48 bits / 6 bytes).
///
/// Represents a Bluetooth device address. Can be parsed from strings like "00:1A:7D:DA:71:13".
#[repr(C, packed)]
#[derive(Copy, Clone, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct BtAddr(pub [u8; 6]);

impl std::fmt::Debug for BtAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5]
        )
    }
}

impl std::fmt::Display for BtAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5]
        )
    }
}

impl str::FromStr for BtAddr {
    type Err = ();

    fn from_str(s: &str) -> Result<BtAddr, ()> {
        let splits_iter = s.split(':');
        let mut addr = BtAddr::any();
        let mut i = 0;
        for split_str in splits_iter {
            if i == 6 || split_str.len() != 2 {
                return Err(());
            } // only 6 values (0 <= i <= 5) are allowed
            let high = (split_str.as_bytes()[0] as char).to_digit(16).ok_or(())?;
            let low = (split_str.as_bytes()[1] as char).to_digit(16).ok_or(())?;
            addr.0[i] = (high * 16 + low) as u8;
            i += 1;
        }
        if i != 6 {
            return Err(());
        }
        Ok(addr)
    }
}

impl BtAddr {
    /// Returns the MAC address `00:00:00:00:00:00`
    ///
    /// # Examples
    ///
    /// ```
    /// use serial_port_bluetooth::BtAddr;
    ///
    /// let any_addr = BtAddr::any();
    /// assert_eq!(any_addr.to_string(), "00:00:00:00:00:00");
    /// ```
    pub fn any() -> BtAddr {
        BtAddr([0, 0, 0, 0, 0, 0])
    }

    /// Linux lower-layers actually hold the address in native byte-order
    /// althrough they are always displayed in network byte-order
    #[doc(hidden)]
    #[inline(always)]
    #[cfg(target_endian = "little")]
    pub fn convert_host_byteorder(mut self) -> BtAddr {
        {
            let (value_1, value_2) = (&mut self.0).split_at_mut(3);
            std::mem::swap(&mut value_1[0], &mut value_2[2]);
            std::mem::swap(&mut value_1[1], &mut value_2[1]);
            std::mem::swap(&mut value_1[2], &mut value_2[0]);
        }

        self
    }

    #[doc(hidden)]
    #[inline(always)]
    #[cfg(target_endian = "big")]
    pub fn convert_host_byteorder(self) -> BtAddr {
        // Public address structure contents are always big-endian
        self
    }
}

/// A device with its a name and address.
///
/// # Examples
///
/// ```
/// use serial_port_bluetooth::BtDevice;
/// use std::str::FromStr;
///
/// let addr = "00:1A:7D:DA:71:13".parse().unwrap();
/// let device = BtDevice::new("My Device".to_string(), addr);
/// println!("{}", device);  // Prints: My Device (00:1A:7D:DA:71:13)
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtDevice {
    /// The name of the device.
    pub name: String,

    /// The MAC address of the device.
    pub addr: BtAddr,
}

impl std::fmt::Display for BtDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} ({})", self.name, self.addr)
    }
}

/// The Bluetooth protocol you can use with this libary.
///
/// Will probably be always `RFCOMM`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum BtProtocol {
    // L2CAP = BTPROTO_L2CAP,
    // HCI = BTPROTO_HCI,
    // SCO = BTPROTO_SCO,
    // BNEP = BTPROTO_BNEP,
    // CMTP = BTPROTO_CMTP,
    // HIDP = BTPROTO_HIDP,
    // AVDTP = BTPROTO_AVDTP
    /// Serial RFCOMM connection to a bluetooth device.
    RFCOMM, // = BTPROTO_RFCOMM */
}

impl BtDevice {
    /// Create a new `BtDevice` manually from a name and addr.
    ///
    /// # Examples
    ///
    /// ```
    /// use serial_port_bluetooth::BtDevice;
    /// use std::str::FromStr;
    ///
    /// let addr = "00:1A:7D:DA:71:13".parse().unwrap();
    /// let device = BtDevice::new("Device Name".to_string(), addr);
    /// assert_eq!(device.name, "Device Name");
    /// ```
    pub fn new(name: String, addr: BtAddr) -> BtDevice {
        BtDevice { name: name, addr: addr }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn btaddr_from_string() {
        match BtAddr::from_str("00:00:00:00:00:00") {
            Ok(addr) => assert_eq!(addr, BtAddr([0u8; 6])),
            Err(_) => panic!(""),
        }

        let fail_strings = [
            "addr : String",
            "00:00:00:00:00",
            "00:00:00:00:00:00:00",
            "-00:00:00:00:00:00",
            "0G:00:00:00:00:00",
        ];
        for &s in &fail_strings {
            match BtAddr::from_str(s) {
                Ok(_) => panic!("Somehow managed to parse \"{}\" as an address?!", s),
                Err(_) => (),
            }
        }
    }

    #[test]
    fn btaddr_to_string() {
        assert_eq!(BtAddr::any().to_string(), "00:00:00:00:00:00");
        assert_eq!(BtAddr([1, 2, 3, 4, 5, 6]).to_string(), "01:02:03:04:05:06");
    }

    #[test]
    fn btaddr_roundtrips_to_from_str() {
        let addr = BtAddr([0, 22, 4, 1, 33, 192]);
        let addr_string = "00:ff:ee:ee:dd:12";

        assert_eq!(addr, BtAddr::from_str(&addr.to_string()).unwrap());
        assert!(addr_string.eq_ignore_ascii_case(&BtAddr::from_str(addr_string).unwrap().to_string()));
    }

    #[cfg(not(feature = "test_without_hardware"))]
    #[test]
    fn creates_rfcomm_socket() {
        BtSocket::new(BtProtocol::RFCOMM).unwrap();
    }

    #[cfg(not(feature = "test_without_hardware"))]
    #[test]
    fn scans_devices() {
        scan_devices().unwrap();
    }
}
