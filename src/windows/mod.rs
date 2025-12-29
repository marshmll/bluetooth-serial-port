use bluetooth::{BtAddr, BtAsync, BtDevice, BtError, BtProtocol};
use mio::{self, event::Source, Interest};
use std;
use std::io::{Read, Write};

#[derive(Debug)]
#[allow(missing_copy_implementations)]
pub struct BtSocket {}

impl BtSocket {
    pub fn new(protocol: BtProtocol) -> Result<BtSocket, BtError> {
        unimplemented!();
    }
    pub fn connect(&mut self, addr: BtAddr) -> BtSocketConnect {
        unimplemented!();
    }
}

impl Source for BtSocket {
    fn register(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        unimplemented!();
    }

    fn reregister(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        unimplemented!();
    }

    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> {
        unimplemented!();
    }
}

impl Read for BtSocket {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        unimplemented!()
    }
}

impl Write for BtSocket {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        unimplemented!()
    }

    fn flush(&mut self) -> std::io::Result<()> {
        unimplemented!()
    }
}

#[derive(Debug)]
pub struct BtSocketConnect<'a> {
    addr: BtAddr,
    socket: &'a mut BtSocket,
}
impl<'a> BtSocketConnect<'a> {
    pub fn new(socket: &'a mut BtSocket, addr: BtAddr) -> Self {
        BtSocketConnect {
            addr: addr.clone(),
            socket: socket,
        }
    }

    pub fn advance(&mut self) -> Result<BtAsync, BtError> {
        unimplemented!();
    }
}

impl<'a> Source for BtSocketConnect<'a> {
    fn register(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        unimplemented!();
    }

    fn reregister(&mut self, registry: &mio::Registry, token: mio::Token, interest: Interest) -> std::io::Result<()> {
        unimplemented!();
    }

    fn deregister(&mut self, registry: &mio::Registry) -> std::io::Result<()> {
        unimplemented!();
    }
}

pub fn scan_devices() -> Result<Vec<BtDevice>, BtError> {
    unimplemented!()
}
