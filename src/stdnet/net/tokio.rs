//! Asynchronous Unix domain sockets for Tokio (feature `tokio`).
//!
//! Create these sockets inside a Tokio runtime with I/O enabled.

use std::io;
use std::os::windows::io::{AsRawSocket, AsSocket, OwnedSocket};
use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll};

use ::tokio::io::{AsyncRead, AsyncWrite, Interest, ReadBuf};
use ::tokio::net::TcpStream;
use windows_sys::Win32::Networking::WinSock::{getpeername, getsockname};

use super::{init, Socket, SocketAddr};

// Tokio has no AsyncFd on Windows. Its TcpStream registers a Winsock handle
// with Mio's AFD poller, which also reports accept readiness. Only use
// protocol-independent operations on this handle; addresses are AF_UNIX.
fn register_nonblocking(socket: Socket) -> io::Result<TcpStream> {
    TcpStream::from_std(OwnedSocket::from(socket).into())
}

fn local_addr(socket: &TcpStream) -> io::Result<SocketAddr> {
    SocketAddr::new(|addr, len| unsafe { getsockname(socket.as_raw_socket() as _, addr, len) })
}

/// A nonblocking Unix domain socket listener.
pub struct UnixListener(TcpStream);

impl UnixListener {
    /// Bind a listener to a filesystem path.
    pub fn bind(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::from_std(super::UnixListener::bind(path)?)
    }

    /// Switch a synchronous listener to nonblocking mode and register it with Tokio.
    pub fn from_std(listener: super::UnixListener) -> io::Result<Self> {
        listener.set_nonblocking(true)?;
        register_nonblocking(listener.0).map(Self)
    }

    /// Wait for one connection. Cancelling the wait leaves the listener usable.
    pub async fn accept(&self) -> io::Result<(UnixStream, SocketAddr)> {
        let (stream, addr) = self
            .0
            .async_io(Interest::READABLE, || {
                super::UnixListener::accept_from(self.0.as_socket())
            })
            .await?;
        Ok((UnixStream::from_std(stream)?, addr))
    }

    /// Return this listener's bound address.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        local_addr(&self.0)
    }
}

/// A nonblocking Unix domain socket implementing Tokio's AsyncRead and AsyncWrite.
pub struct UnixStream(TcpStream);

impl UnixStream {
    /// Connect to a listener without blocking the runtime thread.
    pub async fn connect(path: impl AsRef<Path>) -> io::Result<Self> {
        init();
        let stream = super::UnixStream(Socket::new()?);
        stream.set_nonblocking(true)?;
        match stream.connect_to(path.as_ref()) {
            Ok(()) => return register_nonblocking(stream.0).map(Self),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e),
        }

        // Winsock signals both successful and failed connects as writable.
        let stream = Self(register_nonblocking(stream.0)?);
        stream.0.writable().await?;
        if let Some(error) = stream.0.take_error()? {
            return Err(error);
        }
        Ok(stream)
    }

    /// Switch a synchronous stream to nonblocking mode and register it with Tokio.
    pub fn from_std(stream: super::UnixStream) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        register_nonblocking(stream.0).map(Self)
    }

    /// Return this stream's local address.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        local_addr(&self.0)
    }

    /// Return the remote endpoint's address.
    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        SocketAddr::new(|addr, len| unsafe { getpeername(self.0.as_raw_socket() as _, addr, len) })
    }
}

impl AsyncRead for UnixStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl AsyncWrite for UnixStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}
