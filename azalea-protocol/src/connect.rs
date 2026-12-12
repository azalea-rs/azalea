//! Connect to remote servers/clients.

use std::{
    fmt::{self, Debug, Display},
    io::{self, Cursor},
    marker::PhantomData,
    net::SocketAddr,
};

#[cfg(feature = "online-mode")]
use azalea_auth::{
    game_profile::GameProfile,
    sessionserver::{ClientSessionServerError, ServerSessionServerError},
};
use azalea_crypto::{
    Aes128CfbDec, Aes128CfbEnc,
    key_exchange::{IvPair, SessionKeys},
    new_inbound_keys, new_outbound_keys,
};
use thiserror::Error;
use tokio::{
    io::{AsyncWriteExt, BufStream},
    net::{
        TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf, ReuniteError},
    },
};
use tracing::{error, info, trace};
#[cfg(feature = "online-mode")]
use uuid::Uuid;

use crate::{
    packets::{
        ProtocolPacket,
        config::{ClientboundConfigPacket, ServerboundConfigPacket},
        game::{ClientboundGamePacket, ServerboundGamePacket},
        handshake::{ClientboundHandshakePacket, ServerboundHandshakePacket},
        login::{ClientboundLoginPacket, ServerboundLoginPacket},
        status::{ClientboundStatusPacket, ServerboundStatusPacket},
    },
    read::{ReadPacketError, deserialize_packet, read_raw_packet, try_read_raw_packet},
    write::{serialize_packet, write_raw_packet, write_raw_packets},
};

pub struct RawReadConnection {
    pub read_stream: OwnedReadHalf,
    pub buffer: Cursor<Vec<u8>>,
    pub compression_threshold: Option<u32>,
    pub dec_cipher: Option<Box<Aes128CfbDec>>,
}

pub struct RawWriteConnection {
    pub write_stream: OwnedWriteHalf,
    pub compression_threshold: Option<u32>,
    pub enc_cipher: Option<Box<Aes128CfbEnc>>,
}

/// The read half of a connection.
pub struct ReadConnection<R: ProtocolPacket> {
    pub raw: RawReadConnection,
    _reading: PhantomData<R>,
}

/// The write half of a connection.
pub struct WriteConnection<W: ProtocolPacket> {
    pub raw: RawWriteConnection,
    _writing: PhantomData<W>,
}

/// A connection that can read and write packets.
///
/// # Examples
///
/// Join an offline-mode server and go through the handshake.
/// ```rust,no_run
/// use azalea_protocol::{
///     connect::Connection,
///     packets::{
///         self, ClientIntention, PROTOCOL_VERSION,
///         handshake::ServerboundIntention,
///         login::{ClientboundLoginPacket, ServerboundHello, ServerboundKey},
///     },
///     resolve,
/// };
///
/// #[tokio::main]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let resolved_address = resolve::resolve_address(&"localhost".try_into().unwrap()).await?;
///     let mut conn = Connection::new(&resolved_address).await?;
///
///     // handshake
///     conn.write(
///         Default::default(),
///         ServerboundIntention {
///             protocol_version: PROTOCOL_VERSION,
///             hostname: resolved_address.ip().to_string(),
///             port: resolved_address.port(),
///             intention: ClientIntention::Login,
///         },
///     )
///     .await?;
///
///     let mut conn = conn.login();
///
///     // login
///     conn.write(
///         Default::default(),
///         ServerboundHello {
///             name: "bot".to_owned(),
///             profile_id: uuid::Uuid::nil(),
///         },
///     )
///     .await?;
///
///     let mut pending_compression_threshold = 0;
///     let mut pending_secret_key = None;
///
///     let (conn, game_profile) = loop {
///         let packet = conn.read(Default::default()).await?;
///         match packet {
///             ClientboundLoginPacket::Key(p) => {
///                 let e = azalea_crypto::encrypt(&p.public_key, &p.challenge).unwrap();
///
///                 conn.write(
///                     Default::default(),
///                     ServerboundKey {
///                         key_bytes: e.encrypted_public_key,
///                         encrypted_challenge: e.encrypted_challenge,
///                     },
///                 )
///                 .await?;
///                 pending_secret_key = Some(e.secret_key);
///             }
///             ClientboundLoginPacket::SetupCompression(p) => {
///                 pending_compression_threshold = p.compression_threshold;
///             }
///             ClientboundLoginPacket::ApplyOptions(p) => {
///                 if p.options.compression {
///                     conn.set_compression_threshold(pending_compression_threshold);
///                 }
///                 if p.options.encryption {
///                     let Some(pending_secret_key) = pending_secret_key else {
///                         return Err("missing secret key".into());
///                     };
///                     conn.set_encryption_key(pending_secret_key);
///                 }
///             }
///             ClientboundLoginPacket::LoginFinished(p) => {
///                 break (conn.config(), p.game_profile);
///             }
///             ClientboundLoginPacket::LoginDisconnect(p) => {
///                 eprintln!("login disconnect: {}", p.reason);
///                 return Err("login disconnect".into());
///             }
///             ClientboundLoginPacket::CustomQuery(p) => {}
///             ClientboundLoginPacket::CookieRequest(p) => {
///                 conn.write(
///                     Default::default(),
///                     packets::login::ServerboundCookieResponse {
///                         key: p.key,
///                         payload: None,
///                     },
///                 )
///                 .await?;
///             }
///         }
///     };
///
///     Ok(())
/// }
/// ```
pub struct Connection<R: ProtocolPacket, W: ProtocolPacket> {
    pub reader: ReadConnection<R>,
    pub writer: WriteConnection<W>,
}

impl RawReadConnection {
    pub async fn read(&mut self) -> Result<Box<[u8]>, Box<ReadPacketError>> {
        read_raw_packet::<_>(
            &mut self.read_stream,
            &mut self.buffer,
            self.compression_threshold,
            &mut self.dec_cipher,
        )
        .await
    }

    pub fn try_read(&mut self) -> Result<Option<Box<[u8]>>, Box<ReadPacketError>> {
        try_read_raw_packet::<_>(
            &mut self.read_stream,
            &mut self.buffer,
            self.compression_threshold,
            &mut self.dec_cipher,
        )
    }
}

impl RawWriteConnection {
    pub async fn write(&mut self, ctx: azalea_buf::Ctx<'_>, packet: &[u8]) -> io::Result<()> {
        if let Err(e) = write_raw_packet(
            ctx,
            packet,
            &mut self.write_stream,
            self.compression_threshold,
            &mut self.enc_cipher,
        )
        .await
        {
            // detect broken pipe
            if e.kind() == io::ErrorKind::BrokenPipe {
                info!("Broken pipe, shutting down connection.");
                if let Err(e) = self.shutdown().await {
                    error!("Couldn't shut down: {}", e);
                }
            }
            return Err(e);
        }
        Ok(())
    }

    pub async fn write_batch(
        &mut self,
        ctx: azalea_buf::Ctx<'_>,
        packets: impl Iterator<Item = &[u8]>,
    ) -> io::Result<()> {
        if let Err(e) = write_raw_packets(
            ctx,
            packets,
            &mut self.write_stream,
            self.compression_threshold,
            &mut self.enc_cipher,
        )
        .await
        {
            // detect broken pipe
            if e.kind() == io::ErrorKind::BrokenPipe {
                info!("Broken pipe, shutting down connection.");
                if let Err(e) = self.shutdown().await {
                    error!("Couldn't shut down: {}", e);
                }
            }
            return Err(e);
        }
        Ok(())
    }

    /// End the connection.
    pub async fn shutdown(&mut self) -> io::Result<()> {
        self.write_stream.shutdown().await
    }
}

impl<R> ReadConnection<R>
where
    R: ProtocolPacket + Debug,
{
    /// Read a packet from the stream.
    pub async fn read(&mut self, ctx: azalea_buf::Ctx<'_>) -> Result<R, Box<ReadPacketError>> {
        let raw_packet = self.raw.read().await?;
        deserialize_packet(ctx, &mut Cursor::new(&raw_packet))
    }

    /// Try to read a packet from the stream, or return Ok(None) if there's no
    /// packet.
    pub fn try_read(
        &mut self,
        ctx: azalea_buf::Ctx<'_>,
    ) -> Result<Option<R>, Box<ReadPacketError>> {
        let Some(raw_packet) = self.raw.try_read()? else {
            return Ok(None);
        };
        Ok(Some(deserialize_packet(
            ctx,
            &mut Cursor::new(&raw_packet),
        )?))
    }
}
impl<W> WriteConnection<W>
where
    W: ProtocolPacket + Debug,
{
    /// Write a packet to the server.
    pub async fn write(&mut self, ctx: azalea_buf::Ctx<'_>, packet: W) -> io::Result<()> {
        self.raw
            .write(ctx, &serialize_packet(ctx, &packet).unwrap())
            .await
    }

    /// Write a batch of packets to the server
    pub async fn write_batch(&mut self, ctx: azalea_buf::Ctx<'_>, packets: &[W]) -> io::Result<()> {
        let serialized_packets: Vec<Box<[u8]>> = packets
            .iter()
            .map(|packet| serialize_packet(ctx, packet).unwrap())
            .collect();
        self.raw
            .write_batch(ctx, serialized_packets.iter().map(|data| data.as_ref()))
            .await
    }

    /// End the connection.
    pub async fn shutdown(&mut self) -> io::Result<()> {
        self.raw.shutdown().await
    }
}

impl<R, W> Connection<R, W>
where
    R: ProtocolPacket + Debug,
    W: ProtocolPacket + Debug,
{
    /// Read a packet from the other side of the connection.
    pub async fn read(&mut self, ctx: azalea_buf::Ctx<'_>) -> Result<R, Box<ReadPacketError>> {
        self.reader.read(ctx).await
    }

    /// Try to read a packet from the other side of the connection, or return
    /// Ok(None) if there's no packet to read.
    pub fn try_read(
        &mut self,
        ctx: azalea_buf::Ctx<'_>,
    ) -> Result<Option<R>, Box<ReadPacketError>> {
        self.reader.try_read(ctx)
    }

    /// Write a packet to the other side of the connection.
    pub async fn write(
        &mut self,
        ctx: azalea_buf::Ctx<'_>,
        packet: impl crate::packets::Packet<W>,
    ) -> io::Result<()> {
        let packet = packet.into_variant();
        self.writer.write(ctx, packet).await
    }

    /// Write a batch of packets to the other side of the connection.
    pub async fn write_batch(&mut self, ctx: azalea_buf::Ctx<'_>, packets: &[W]) -> io::Result<()> {
        self.writer.write_batch(ctx, packets).await
    }

    /// Split the reader and writer into two objects.
    ///
    /// This doesn't allocate.
    #[must_use]
    pub fn into_split(self) -> (ReadConnection<R>, WriteConnection<W>) {
        (self.reader, self.writer)
    }

    /// Split the reader and writer into the state-agnostic
    /// [`RawReadConnection`] and [`RawWriteConnection`] types.
    ///
    /// This is meant to help with some types of proxies.
    #[must_use]
    pub fn into_split_raw(self) -> (RawReadConnection, RawWriteConnection) {
        (self.reader.raw, self.writer.raw)
    }
}

#[derive(Debug, Error)]
pub enum ConnectionError {
    #[error("{0}")]
    Io(#[from] io::Error),
}

use socks5_impl::UserKey;

/// An address and authentication method for connecting to a SOCKS5 proxy.
#[derive(Clone, Debug)]
pub struct Proxy {
    pub addr: SocketAddr,
    pub auth: Option<UserKey>,
}

impl Proxy {
    pub fn new(addr: SocketAddr, auth: Option<UserKey>) -> Self {
        Self { addr, auth }
    }
}
impl Display for Proxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "socks5://")?;
        if let Some(auth) = &self.auth {
            write!(f, "{auth}@")?;
        }
        write!(f, "{}", self.addr)
    }
}

#[cfg(feature = "online-mode")]
impl From<Proxy> for reqwest::Proxy {
    fn from(proxy: Proxy) -> Self {
        reqwest::Proxy::all(proxy.to_string())
            .expect("azalea proxies should not fail to parse as reqwest proxies")
    }
}

impl Connection<ClientboundHandshakePacket, ServerboundHandshakePacket> {
    /// Create a new connection to the given address.
    pub async fn new(address: &SocketAddr) -> Result<Self, ConnectionError> {
        let stream = TcpStream::connect(address).await?;

        // enable tcp_nodelay
        stream.set_nodelay(true)?;

        Self::new_from_stream(stream).await
    }

    /// Create a new connection to the given address and SOCKS5 proxy.
    ///
    /// If you're not using a proxy, use [`Self::new`] instead.
    pub async fn new_with_proxy(
        address: &SocketAddr,
        proxy: Proxy,
    ) -> Result<Self, ConnectionError> {
        let proxy_stream = TcpStream::connect(proxy.addr).await?;
        let mut stream = BufStream::new(proxy_stream);

        let _ = socks5_impl::client::connect(&mut stream, address, proxy.auth)
            .await
            .map_err(io::Error::other)?;

        Self::new_from_stream(stream.into_inner()).await
    }

    /// Create a new connection from an existing stream.
    ///
    /// Useful if you want to set custom options on the stream. Otherwise, just
    /// use [`Self::new`].
    pub async fn new_from_stream(stream: TcpStream) -> Result<Self, ConnectionError> {
        let (read_stream, write_stream) = stream.into_split();

        Ok(Connection {
            reader: ReadConnection {
                raw: RawReadConnection {
                    read_stream,
                    buffer: Cursor::new(Vec::new()),
                    compression_threshold: None,
                    dec_cipher: None,
                },
                _reading: PhantomData,
            },
            writer: WriteConnection {
                raw: RawWriteConnection {
                    write_stream,
                    compression_threshold: None,
                    enc_cipher: None,
                },
                _writing: PhantomData,
            },
        })
    }

    /// Change our state from handshake to login.
    ///
    /// This is the state that is used for logging in.
    #[must_use]
    pub fn login(self) -> Connection<ClientboundLoginPacket, ServerboundLoginPacket> {
        Connection::from(self)
    }

    /// Change our state from handshake to status.
    ///
    /// This is the state that is used for pinging the server.
    #[must_use]
    pub fn status(self) -> Connection<ClientboundStatusPacket, ServerboundStatusPacket> {
        Connection::from(self)
    }
}

impl Connection<ClientboundLoginPacket, ServerboundLoginPacket> {
    /// Set our compression threshold, i.e. the maximum size that a packet is
    /// allowed to be without getting compressed.
    ///
    /// Setting it to 0 means every packet will be compressed. If you set it to
    /// less than 0 then compression is disabled.
    pub fn set_compression_threshold(&mut self, threshold: i32) {
        // if you pass a threshold of less than 0, compression is disabled
        if threshold >= 0 {
            self.reader.raw.compression_threshold = Some(threshold as u32);
            self.writer.raw.compression_threshold = Some(threshold as u32);
        } else {
            self.reader.raw.compression_threshold = None;
            self.writer.raw.compression_threshold = None;
        }
    }

    /// Set the encryption keys for encrypting and decrypting packets.
    pub fn set_encryption_key(&mut self, session_keys: &SessionKeys, iv_seeds: &IvPair) {
        trace!("Enabled protocol encryption");

        let inbound_keys = new_inbound_keys(session_keys, iv_seeds);
        let outbound_keys = new_outbound_keys(session_keys, iv_seeds);

        self.reader.raw.dec_cipher = Some(Box::new(inbound_keys));
        self.writer.raw.enc_cipher = Some(Box::new(outbound_keys));
    }

    /// Change our state from login to configuration.
    ///
    /// This is the state where the server sends us the registries and the
    /// resource pack.
    #[must_use]
    pub fn config(self) -> Connection<ClientboundConfigPacket, ServerboundConfigPacket> {
        Connection::from(self)
    }

    /// Authenticate with Minecraft's servers, which is required to join
    /// online-mode servers.
    ///
    /// This must happen when you get a [`ClientboundLoginPacket::Key`] packet.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use azalea_auth::AuthResult;
    /// use azalea_protocol::{
    ///     connect::Connection,
    ///     packets::login::{ClientboundLoginPacket, ServerboundKey},
    /// };
    /// use uuid::Uuid;
    /// # use azalea_protocol::address::ServerAddr;
    ///
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// let AuthResult {
    ///     access_token,
    ///     profile,
    /// } = azalea_auth::auth("example@example.com", azalea_auth::AuthOpts::default())
    ///     .await
    ///     .expect("Couldn't authenticate");
    /// #
    /// # let address = ServerAddr::try_from("example@example.com").unwrap();
    /// # let resolved_address = azalea_protocol::resolve::resolve_address(&address).await?;
    ///
    /// let mut conn = Connection::new(&resolved_address).await?;
    ///
    /// // transition to the login state, in a real program we would have done a handshake first
    /// let mut conn = conn.login();
    ///
    /// let mut pending_secret_key = None;
    /// match conn.read(Default::default()).await? {
    ///     ClientboundLoginPacket::Key(p) => {
    ///         // tell Mojang we're joining the server & enable encryption
    ///         let e = azalea_crypto::encrypt(&p.public_key, &p.challenge).unwrap();
    ///         conn.authenticate(&access_token, &profile.id, e.secret_key, &p, None)
    ///             .await?;
    ///         conn.write(
    ///             Default::default(),
    ///             ServerboundKey {
    ///                 key_bytes: e.encrypted_public_key,
    ///                 encrypted_challenge: e.encrypted_challenge,
    ///             },
    ///         )
    ///         .await?;
    ///     }
    ///     ClientboundLoginPacket::ApplyOptions(p) => {
    ///         if p.options.encryption {
    ///             let Some(pending_secret_key) = pending_secret_key else {
    ///                 return Err("missing secret key".into());
    ///             };
    ///             conn.set_encryption_key(pending_secret_key);
    ///         }
    ///     }
    ///     _ => {}
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[cfg(feature = "online-mode")]
    pub async fn authenticate(
        &self,
        access_token: &str,
        uuid: &Uuid,
        digest: &str,
        sessionserver_proxy: Option<Proxy>,
    ) -> Result<(), ClientSessionServerError> {
        use azalea_auth::sessionserver::{self, SessionServerJoinOpts};

        sessionserver::join(SessionServerJoinOpts {
            access_token,
            uuid,
            digest,
            proxy: sessionserver_proxy.map(Proxy::into),
        })
        .await
    }
}

impl Connection<ServerboundHandshakePacket, ClientboundHandshakePacket> {
    /// Change our state from handshake to login.
    ///
    /// This is the state that is used while negotiating encryption and
    /// authenticating with Mojang.
    #[must_use]
    pub fn login(self) -> Connection<ServerboundLoginPacket, ClientboundLoginPacket> {
        Connection::from(self)
    }

    /// Change our state from handshake to status.
    ///
    /// This is the state that is used for pinging the server.
    #[must_use]
    pub fn status(self) -> Connection<ServerboundStatusPacket, ClientboundStatusPacket> {
        Connection::from(self)
    }
}

impl Connection<ServerboundLoginPacket, ClientboundLoginPacket> {
    /// Set our compression threshold, i.e. the maximum size that a packet is
    /// allowed to be without getting compressed.
    ///
    /// If you set it to less than 0 then compression gets disabled.
    pub fn set_compression_threshold(&mut self, threshold: i32) {
        // if you pass a threshold of less than 0, compression is disabled
        if threshold >= 0 {
            self.reader.raw.compression_threshold = Some(threshold as u32);
            self.writer.raw.compression_threshold = Some(threshold as u32);
        } else {
            self.reader.raw.compression_threshold = None;
            self.writer.raw.compression_threshold = None;
        }
    }

    /// Set the encryption keys for encrypting and decrypting packets.
    pub fn set_encryption_key(&mut self, session_keys: &SessionKeys, iv_seeds: &IvPair) {
        trace!("Enabled protocol encryption");

        let inbound_keys = new_inbound_keys(session_keys, iv_seeds);
        let outbound_keys = new_outbound_keys(session_keys, iv_seeds);

        self.reader.raw.dec_cipher = Some(Box::new(inbound_keys));
        self.writer.raw.enc_cipher = Some(Box::new(outbound_keys));
    }

    /// Change our state from login to game.
    ///
    /// This is the state that's used when the client is actually in the game.
    #[must_use]
    pub fn game(self) -> Connection<ServerboundGamePacket, ClientboundGamePacket> {
        Connection::from(self)
    }

    /// Verify connecting clients have authenticated with Minecraft's servers.
    /// This must happen after the client sends a `ServerboundLoginPacket::Key`
    /// packet.
    #[cfg(feature = "online-mode")]
    pub async fn authenticate(
        &self,
        username: &str,
        public_key: &[u8],
        private_key: &[u8; 16],
        ip: Option<&str>,
    ) -> Result<GameProfile, ServerSessionServerError> {
        azalea_auth::sessionserver::serverside_auth(username, public_key, private_key, ip).await
    }

    /// Change our state back to configuration.
    #[must_use]
    pub fn config(self) -> Connection<ServerboundConfigPacket, ClientboundConfigPacket> {
        Connection::from(self)
    }
}

impl Connection<ServerboundConfigPacket, ClientboundConfigPacket> {
    /// Change our state from configuration to game.
    ///
    /// This is the state that's used when the client is actually in the world.
    #[must_use]
    pub fn game(self) -> Connection<ServerboundGamePacket, ClientboundGamePacket> {
        Connection::from(self)
    }
}

impl Connection<ClientboundConfigPacket, ServerboundConfigPacket> {
    /// Change our state from configuration to game.
    ///
    /// This is the state that's used when the client is actually in the world.
    #[must_use]
    pub fn game(self) -> Connection<ClientboundGamePacket, ServerboundGamePacket> {
        Connection::from(self)
    }
}

impl Connection<ClientboundGamePacket, ServerboundGamePacket> {
    /// Change our state back to configuration.
    #[must_use]
    pub fn config(self) -> Connection<ClientboundConfigPacket, ServerboundConfigPacket> {
        Connection::from(self)
    }
}
impl Connection<ServerboundGamePacket, ClientboundGamePacket> {
    /// Change our state back to configuration.
    #[must_use]
    pub fn config(self) -> Connection<ServerboundConfigPacket, ClientboundConfigPacket> {
        Connection::from(self)
    }
}

// rust doesn't let us implement From because allegedly it conflicts with
// `core`'s "impl<T> From<T> for T" so we do this instead
impl<R1, W1> Connection<R1, W1>
where
    R1: ProtocolPacket + Debug,
    W1: ProtocolPacket + Debug,
{
    /// Creates a `Connection` of a type from a `Connection` of another type.
    /// Useful for servers or custom packets.
    #[must_use]
    pub fn from<R2, W2>(connection: Connection<R1, W1>) -> Connection<R2, W2>
    where
        R2: ProtocolPacket + Debug,
        W2: ProtocolPacket + Debug,
    {
        Connection {
            reader: ReadConnection {
                raw: connection.reader.raw,
                _reading: PhantomData,
            },
            writer: WriteConnection {
                raw: connection.writer.raw,
                _writing: PhantomData,
            },
        }
    }

    /// Convert an existing `TcpStream` into a `Connection`. Useful for servers.
    pub fn wrap(stream: TcpStream) -> Connection<R1, W1> {
        let (read_stream, write_stream) = stream.into_split();

        Connection {
            reader: ReadConnection {
                raw: RawReadConnection {
                    read_stream,
                    buffer: Cursor::new(Vec::new()),
                    compression_threshold: None,
                    dec_cipher: None,
                },
                _reading: PhantomData,
            },
            writer: WriteConnection {
                raw: RawWriteConnection {
                    write_stream,
                    compression_threshold: None,
                    enc_cipher: None,
                },
                _writing: PhantomData,
            },
        }
    }

    /// Convert from a `Connection` into a `TcpStream`. Useful for servers.
    pub fn unwrap(self) -> Result<TcpStream, ReuniteError> {
        self.reader
            .raw
            .read_stream
            .reunite(self.writer.raw.write_stream)
    }
}
