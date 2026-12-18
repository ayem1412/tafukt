//! Opening a TCP connection to a peer, exchanging handshakes, then sending and receiving
//! messages.

use std::{io, net::SocketAddr, time::Duration};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time,
};

use super::{ConnectionError, Handshake, HandshakeError, Message};

/// Longest time a peer gets to accept the connection and answer the handshake.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Starting capacity of the read buffer: room for a 16 KiB block and the next message.
const READ_CAPACITY: usize = 32 * 1024;

/// An open connection to a peer that has answered our handshake for the same torrent.
#[derive(Debug)]
pub struct PeerConnection {
    /// The TCP stream to the peer.
    stream: TcpStream,
    /// The handshake the peer answered with.
    remote: Handshake,
    /// Bytes received from the peer that do not form a whole message yet.
    read_buf: Vec<u8>,
    /// The encoded message being sent, kept to reuse its allocation.
    write_buf: Vec<u8>,
}

impl PeerConnection {
    /// Connects to the peer at `addr`, sends `handshake` and waits for the peer's answer.
    ///
    /// The whole exchange must finish within 10 seconds.
    ///
    /// # Errors
    ///
    /// Returns [`ConnectionError::Io`] if the connection cannot be opened or breaks,
    /// [`ConnectionError::Timeout`] if the peer takes too long, and
    /// [`ConnectionError::Handshake`] if its answer is malformed or names another torrent.
    pub async fn connect(addr: SocketAddr, handshake: Handshake) -> Result<Self, ConnectionError> {
        Self::connect_within(addr, handshake, HANDSHAKE_TIMEOUT).await
    }

    /// Does what [`PeerConnection::connect`] does, with `timeout` as the time limit.
    pub(crate) async fn connect_within(
        addr: SocketAddr,
        handshake: Handshake,
        timeout: Duration,
    ) -> Result<Self, ConnectionError> {
        time::timeout(timeout, Self::exchange(addr, handshake))
            .await
            .unwrap_or(Err(ConnectionError::Timeout))
    }

    /// Returns the handshake the peer answered with, which holds its id and extension bits.
    #[must_use]
    pub const fn remote(&self) -> &Handshake {
        &self.remote
    }

    /// Sends `message` to the peer.
    ///
    /// # Errors
    ///
    /// Returns [`ConnectionError::Message`] if the message is too long to send, and
    /// [`ConnectionError::Io`] if writing to the connection fails.
    pub async fn send(&mut self, message: &Message) -> Result<(), ConnectionError> {
        self.write_buf.clear();
        message.encode(&mut self.write_buf)?;
        self.stream.write_all(&self.write_buf).await?;
        Ok(())
    }

    /// Waits for the next message from the peer.
    ///
    /// Keep-alives are returned like any other message. There is no time limit: wrap the call
    /// in a timeout to give up on a silent peer.
    ///
    /// # Errors
    ///
    /// Returns [`ConnectionError::Closed`] if the peer closed the connection between two
    /// messages, [`ConnectionError::Io`] if reading fails or the peer closed it in the middle
    /// of a message, and [`ConnectionError::Message`] if the peer sent a message that cannot
    /// be read. After an error the connection should be dropped.
    pub async fn recv(&mut self) -> Result<Message, ConnectionError> {
        loop {
            if let Some((message, used)) = Message::decode(&self.read_buf)? {
                self.read_buf.drain(..used);
                return Ok(message);
            }

            if self.stream.read_buf(&mut self.read_buf).await? == 0 {
                return Err(if self.read_buf.is_empty() {
                    ConnectionError::Closed
                } else {
                    io::Error::from(io::ErrorKind::UnexpectedEof).into()
                });
            }
        }
    }

    /// Opens the connection and swaps handshakes, with no time limit.
    async fn exchange(addr: SocketAddr, handshake: Handshake) -> Result<Self, ConnectionError> {
        let mut stream = TcpStream::connect(addr).await?;
        stream.write_all(&handshake.encode()).await?;

        let mut reply = [0; Handshake::LEN];
        stream.read_exact(&mut reply).await?;

        let remote = Handshake::decode(&reply)?;
        if remote.info_hash != handshake.info_hash {
            return Err(HandshakeError::InfoHashMismatch.into());
        }

        Ok(Self {
            stream,
            remote,
            read_buf: Vec::with_capacity(READ_CAPACITY),
            write_buf: Vec::new(),
        })
    }
}
