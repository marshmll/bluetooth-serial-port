extern crate mio;
extern crate serial_port_bluetooth;
use mio::{Interest, Poll, Token};
use serial_port_bluetooth::{BtProtocol, BtSocket};
use std::io::{Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // scan for devices
    let devices = serial_port_bluetooth::scan_devices()?;
    if devices.len() == 0 {
        panic!("No devices found");
    }

    // "device.addr" is the MAC address of the device
    let device = &devices[0];
    println!("Connecting to `{}` ({})", device.name, device.addr.to_string());

    // create and connect the RFCOMM socket
    let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
    socket.connect(device.addr)?;

    // BtSocket implements the `Read` and `Write` traits (they're blocking)
    let mut buffer = [0; 10];
    let num_bytes_read = socket.read(&mut buffer[..])?;
    let num_bytes_written = socket.write(&buffer[0..num_bytes_read])?;
    println!("Read `{}` bytes, wrote `{}` bytes", num_bytes_read, num_bytes_written);

    // BtSocket also implements `mio::event::Source` for async IO
    let poll = Poll::new()?;
    let mut socket = BtSocket::new(BtProtocol::RFCOMM)?;
    socket.connect(device.addr)?;
    poll.registry().register(&mut socket, Token(0), Interest::READABLE | Interest::WRITABLE)?;
    // loop { ... poll events and wait for socket to be readable/writable ... }
    Ok(())
}
