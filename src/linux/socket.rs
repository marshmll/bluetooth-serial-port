extern crate libc;
extern crate mio;
extern crate nix;

use super::sdp::{QueryRFCOMMChannel, QueryRFCOMMChannelStatus};
use crate::bluetooth::{BtAddr, BtAsync, BtError, BtProtocol};
use mio::{event::Source, Interest};
use std;
use std::io::{Read, Write};
use std::mem;
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::net::UnixStream;

pub fn create_error_from_errno(message: &str, errno: i32) -> BtError {
    BtError::Errno(errno as u32, format!("{}: {}", message, std::io::Error::from_raw_os_error(errno)))
}

pub fn create_error_from_last(message: &str) -> BtError {
    let errno = nix::errno::Errno::last_raw();
    create_error_from_errno(message, errno)
}

const AF_BLUETOOTH: i32 = 31;

const BTPROTO_L2CAP: isize = 0;
const BTPROTO_HCI: isize = 1;
const BTPROTO_SCO: isize = 2;
const BTPROTO_RFCOMM: isize = 3;
const BTPROTO_BNEP: isize = 4;
const BTPROTO_CMTP: isize = 5;
const BTPROTO_HIDP: isize = 6;
const BTPROTO_AVDTP: isize = 7;

#[allow(dead_code)]
enum BtProtocolBlueZ {
    L2CAP = BTPROTO_L2CAP,
    HCI = BTPROTO_HCI,
    SCO = BTPROTO_SCO,
    RFCOMM = BTPROTO_RFCOMM,
    BNEP = BTPROTO_BNEP,
    CMTP = BTPROTO_CMTP,
    HIDP = BTPROTO_HIDP,
    AVDTP = BTPROTO_AVDTP,
}

#[repr(C)]
#[derive(Copy, Debug, Clone)]
struct SockaddrRc {
    rc_family: libc::sa_family_t,
    rc_bdaddr: BtAddr,
    rc_channel: u8,
}

#[derive(Debug)]
pub struct BtSocket {
    stream: UnixStream,
}

impl BtSocket {
    pub fn new(proto: BtProtocol) -> Result<BtSocket, BtError> {
        match proto {
            BtProtocol::RFCOMM => {
                let fd = unsafe { libc::socket(AF_BLUETOOTH, libc::SOCK_STREAM, BtProtocolBlueZ::RFCOMM as i32) };
                if fd < 0 {
                    Err(create_error_from_last("Failed to create Bluetooth socket"))
                } else {
                    Ok(BtSocket::from(fd))
                }
            }
        }
    }

    pub fn connect<'a>(&'a mut self, addr: BtAddr) -> BtSocketConnect<'a> {
        let addr = addr.convert_host_byteorder();

        BtSocketConnect::new(self, addr)
    }
}

impl From<nix::Error> for BtError {
    fn from(e: nix::Error) -> BtError {
        let errno = nix::errno::Errno::last_raw() as u32;
        BtError::Errno(errno, e.to_string())
    }
}

impl From<RawFd> for BtSocket {
    fn from(rawfd: RawFd) -> BtSocket {
        BtSocket {
            stream: unsafe { UnixStream::from_raw_fd(rawfd) },
        }
    }
}

impl Source for BtSocket {
    /// Registers the socket with a mio event registry.
    ///
    /// This enables non-blocking polling of the socket for I/O events.
    fn register(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        mio::unix::SourceFd(&self.stream.as_raw_fd()).register(registry, token, interest)
    }

    /// Re-registers the socket with updated interest flags.
    fn reregister(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        mio::unix::SourceFd(&self.stream.as_raw_fd()).reregister(registry, token, interest)
    }

    /// Deregisters the socket from the event registry.
    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> {
        mio::unix::SourceFd(&self.stream.as_raw_fd()).deregister(registry)
    }
}

impl Read for BtSocket {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.stream.read(buf)
    }
}

impl Write for BtSocket {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.stream.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

#[derive(Debug)]
enum BtSocketConnectState {
    /// Performing Service Discovery Protocol (SDP) query to find the RFCOMM channel
    SDPSearch,
    /// Establishing the actual RFCOMM connection to the device
    Connect,
    /// Connection process is complete
    Done,
}

#[derive(Debug)]
pub struct BtSocketConnect<'a> {
    addr: BtAddr,
    pollfd: RawFd,
    state: BtSocketConnectState,
    socket: &'a mut BtSocket,
    query: QueryRFCOMMChannel,
}
impl<'a> BtSocketConnect<'a> {
    /// Creates a new connection state manager for the given socket and address.
    pub fn new(socket: &'a mut BtSocket, addr: BtAddr) -> Self {
        BtSocketConnect {
            addr: addr.clone(),
            pollfd: 0,
            query: QueryRFCOMMChannel::new(addr),
            socket: socket,
            state: BtSocketConnectState::SDPSearch,
        }
    }

    /// Advances the connection state machine to the next step.
    ///
    /// This drives both the SDP discovery and connection phases. Returns either:
    /// - `BtAsync::WaitFor` when the socket or SDP query needs monitoring for events
    /// - `BtAsync::Done` when the connection is established
    pub fn advance(&mut self) -> Result<BtAsync<'_>, BtError> {
        match &self.state {
            &BtSocketConnectState::SDPSearch => {
                match self.query.advance()? {
                    // Forward SDP's pleas for another round
                    QueryRFCOMMChannelStatus::WaitReadable(fd) => {
                        self.pollfd = fd;
                        Ok(BtAsync::WaitFor(self, Interest::READABLE))
                    }

                    QueryRFCOMMChannelStatus::WaitWritable(fd) => {
                        self.pollfd = fd;
                        Ok(BtAsync::WaitFor(self, Interest::WRITABLE))
                    }

                    // Received channel number, start actual connection
                    QueryRFCOMMChannelStatus::Done(channel) => {
                        let full_address: SockaddrRc = SockaddrRc {
                            rc_family: AF_BLUETOOTH as u16,
                            rc_bdaddr: self.addr,
                            rc_channel: channel,
                        };

                        self.pollfd = self.socket.stream.as_raw_fd();
                        if unsafe { libc::connect(self.pollfd, mem::transmute(&full_address), size_of::<SockaddrRc>() as u32) } < 0 {
                            Err(create_error_from_last("Failed to connect() to target device"))
                        } else {
                            self.state = BtSocketConnectState::Connect;
                            Ok(BtAsync::WaitFor(self, Interest::WRITABLE))
                        }
                    }
                }
            }

            &BtSocketConnectState::Connect => {
                // First check if socket is actually connected using `getpeername()`
                let mut full_address: SockaddrRc = SockaddrRc {
                    rc_family: AF_BLUETOOTH as u16,
                    rc_bdaddr: BtAddr::any(),
                    rc_channel: 0,
                };
                let mut socklen: libc::socklen_t = size_of::<SockaddrRc>() as libc::socklen_t;
                if unsafe { libc::getpeername(self.pollfd, mem::transmute(&mut full_address), &mut socklen) } < 0 {
                    if nix::errno::Errno::last_raw() == libc::ENOTCONN {
                        // Connection has failed – obtain actual error code using `read()`
                        let mut buf = [0u8; 1];
                        use std::os::unix::io::BorrowedFd;
                        let _result = nix::unistd::read(unsafe { BorrowedFd::borrow_raw(self.pollfd) }, &mut buf);
                        Err(create_error_from_last("Failed to connect() to target device"))
                    } else {
                        // Some unexpected error
                        Err(create_error_from_last("getpeername() failed"))
                    }
                } else {
                    self.state = BtSocketConnectState::Done;
                    Ok(BtAsync::Done)
                }
            }

            &BtSocketConnectState::Done => {
                panic!("Trying advance `BtSocketConnect` from `Done` state");
            }
        }
    }
}

impl<'a> Source for BtSocketConnect<'a> {
    fn register(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        mio::unix::SourceFd(&self.pollfd).register(registry, token, interest)
    }

    fn reregister(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        mio::unix::SourceFd(&self.pollfd).reregister(registry, token, interest)
    }

    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> {
        mio::unix::SourceFd(&self.pollfd).deregister(registry)
    }
}
