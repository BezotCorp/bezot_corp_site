use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    time::Duration,
};

/// Best-effort notification between processes on the local machine.
///
/// Signals carry no application data and do not guarantee delivery.
pub struct LocalSignal {
    socket: UdpSocket,
}

impl LocalSignal {
    pub fn bind() -> io::Result<Self> {
        Ok(Self {
            socket: UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?,
        })
    }

    pub fn address(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn send(address: SocketAddr) -> io::Result<()> {
        if !address.ip().is_loopback() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Signal destination must be local",
            ));
        }

        let socket = Self::bind()?;
        socket.socket.send_to(&[1], address)?;
        Ok(())
    }

    pub fn wait(&self, maximum: Duration) -> io::Result<()> {
        if maximum.is_zero() {
            return Ok(());
        }

        self.socket.set_read_timeout(Some(maximum))?;

        let mut buffer = [0_u8; 1];

        match self.socket.recv_from(&mut buffer) {
            Ok(_) => Ok(()),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
}
