//! A packet-logging proxy built with `azalea-protocol`, based on the
//! `handshake_proxy` example.
//!
//! You should adjust the constant variables defined below.
//!
//! When running the proxy, the following `.txt` files will be created:
//! - `serverbound.txt` - Every packet that was sent to the target server, as
//!   parsed by Azalea.
//! - `clientbound.txt` - Every packet that was sent to the client, as parsed by
//!   Azalea.
//! - `combined.txt` - The combined serverbound and clientbound logs combined
//!   into one file.

use std::{
    error::Error,
    fmt::Debug,
    io::Cursor,
    str::FromStr,
    sync::{Arc, LazyLock},
};

use azalea_protocol::{
    account::Account,
    address::ServerAddr,
    connect::Connection,
    packets::{
        self, ClientIntention, PROTOCOL_VERSION, VERSION_NAME,
        config::{ClientboundConfigPacket, ServerboundConfigPacket},
        game::{ClientboundGamePacket, ServerboundGamePacket},
        handshake::{
            ClientboundHandshakePacket, ServerboundHandshakePacket,
            s_intention::ServerboundIntention,
        },
        login::{
            ClientboundLoginFinished, ClientboundLoginPacket, ServerboundLoginAcknowledged,
            ServerboundLoginPacket, c_apply_options::PendingConnectionOpts,
        },
        status::{
            ServerboundStatusPacket,
            c_pong_response::ClientboundPongResponse,
            c_status_response::{ClientboundStatusResponse, Players, Version},
        },
    },
    read::{ReadPacketError, deserialize_packet},
    resolver::resolve_address,
};
use eyre::bail;
use futures::FutureExt;
use tokio::{
    fs::File,
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    sync::Mutex,
};
use tracing::{Level, debug, error, info, warn};

/// The address that the proxy server will be created at.
const LISTEN_ADDR: &str = "127.0.0.1:25566";
/// The destination server that the proxy will connect to.
const TARGET_ADDR: &str = "localhost";
/// The account to join as. If this isn't an email, then it will try to join as
/// offline-mode.
const ACCOUNT: &str = "example@example.com";

const PROXY_DESC: &str = "An Azalea Minecraft Proxy";
// String must be formatted like "data:image/png;base64,<data>"
static PROXY_FAVICON: LazyLock<Option<String>> = LazyLock::new(|| None);
static PROXY_VERSION: LazyLock<Option<Version>> = LazyLock::new(|| {
    Some(Version {
        name: VERSION_NAME.to_string(),
        protocol: PROTOCOL_VERSION,
    })
});
const PROXY_PLAYERS: Option<Players> = Some(Players {
    max: 1,
    online: 0,
    sample: Vec::new(),
});
const PROXY_SECURE_CHAT: Option<bool> = Some(false);

#[tokio::main]
async fn main() -> eyre::Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .init();

    // Bind to an address and port
    let listener = TcpListener::bind(LISTEN_ADDR).await?;

    info!("Listening on {LISTEN_ADDR}, proxying to {TARGET_ADDR}");

    loop {
        // When a connection is made, pass it off to another thread
        let (stream, _) = listener.accept().await?;
        tokio::spawn(handle_connection(stream));
    }
}

async fn handle_connection(stream: TcpStream) -> eyre::Result<()> {
    stream.set_nodelay(true)?;
    let ip = stream.peer_addr()?;
    let mut conn: Connection<ServerboundHandshakePacket, ClientboundHandshakePacket> =
        Connection::wrap(stream);

    // The first packet sent from a client is the intent packet.
    // This specifies whether the client is pinging
    // the server or is going to join the game.
    let intent = match conn.read(Default::default()).await {
        Ok(packet) => match packet {
            ServerboundHandshakePacket::Intention(packet) => {
                info!(
                    "New connection from {}, hostname {:?}:{}, version {}, {:?}",
                    ip.ip(),
                    packet.hostname,
                    packet.port,
                    packet.protocol_version,
                    packet.intention
                );
                packet
            }
        },
        Err(e) => {
            let e = e.into();
            warn!("Error during intent: {e}");
            return Err(e);
        }
    };

    match intent.intention {
        // If the client is pinging the proxy, reply with the information below.
        ClientIntention::Status => {
            let mut conn = conn.status();
            loop {
                match conn.read(Default::default()).await {
                    Ok(p) => match p {
                        ServerboundStatusPacket::StatusRequest(_) => {
                            conn.write(
                                Default::default(),
                                ClientboundStatusResponse {
                                    description: PROXY_DESC.into(),
                                    favicon: PROXY_FAVICON.clone(),
                                    players: PROXY_PLAYERS.clone(),
                                    version: PROXY_VERSION.clone(),
                                    enforces_secure_chat: PROXY_SECURE_CHAT,
                                    contact: None,
                                },
                            )
                            .await?;
                        }
                        ServerboundStatusPacket::PingRequest(p) => {
                            conn.write(
                                Default::default(),
                                ClientboundPongResponse { time: p.time },
                            )
                            .await?;
                            break;
                        }
                    },
                    Err(e) => match *e {
                        ReadPacketError::ConnectionClosed => {
                            break;
                        }
                        e => {
                            warn!("Error during status: {e}");
                            return Err(e.into());
                        }
                    },
                }
            }
        }
        // If the client intends to join the proxy, wait for them to send the
        // `Hello` packet to log their username and uuid, then start proxying
        // their connection.
        ClientIntention::Login => {
            let mut conn = conn.login();
            loop {
                match conn.read(Default::default()).await {
                    Ok(p) => {
                        if let ServerboundLoginPacket::Hello(hello) = p {
                            info!(
                                "Player \'{}\' from {} logging in with uuid: {}",
                                hello.name,
                                ip.ip(),
                                hello.profile_id.to_string()
                            );

                            tokio::spawn(proxy_conn(conn).map(|r| {
                                if let Err(e) = r {
                                    error!("Failed to proxy: {e}");
                                }
                            }));

                            break;
                        }
                    }
                    Err(e) => match *e {
                        ReadPacketError::ConnectionClosed => {
                            break;
                        }
                        e => {
                            warn!("Error during login: {e}");
                            return Err(e.into());
                        }
                    },
                }
            }
        }
        ClientIntention::Transfer => {
            warn!("Client attempted to join via transfer")
        }
    }

    Ok(())
}

#[derive(Clone)]
struct Logger {
    in_game_state: Arc<Mutex<bool>>,

    serverbound_txt: Arc<Mutex<File>>,
    clientbound_txt: Arc<Mutex<File>>,
    combined_txt: Arc<Mutex<File>>,
}
impl Logger {
    async fn new() -> Self {
        Self {
            in_game_state: Mutex::new(false).into(),

            serverbound_txt: Mutex::new(File::create("serverbound.txt").await.unwrap()).into(),
            clientbound_txt: Mutex::new(File::create("clientbound.txt").await.unwrap()).into(),
            combined_txt: Mutex::new(File::create("combined.txt").await.unwrap()).into(),
        }
    }

    async fn write_serverbound_parsed(&self, decoded_packet: &(dyn Debug + Send + Sync)) {
        let timestamp = chrono::Utc::now();
        let _ = self
            .serverbound_txt
            .lock()
            .await
            .write_all(format!("{timestamp} {decoded_packet:?}\n").as_bytes())
            .await;
        let _ = self
            .combined_txt
            .lock()
            .await
            .write_all(format!("{timestamp} <- {decoded_packet:?}\n").as_bytes())
            .await;
    }
    async fn write_clientbound_parsed(&self, decoded_packet: &(dyn Debug + Send + Sync)) {
        let timestamp = chrono::Utc::now();
        let _ = self
            .clientbound_txt
            .lock()
            .await
            .write_all(format!("{timestamp} {decoded_packet:?}\n").as_bytes())
            .await;
        let _ = self
            .combined_txt
            .lock()
            .await
            .write_all(format!("{timestamp} -> {decoded_packet:?}\n").as_bytes())
            .await;
    }

    async fn write_serverbound(&self, packet: &[u8]) {
        if *self.in_game_state.lock().await {
            if let Ok(decoded_packet) = deserialize_packet::<ServerboundGamePacket>(
                Default::default(),
                &mut Cursor::new(packet),
            ) {
                self.write_serverbound_parsed(&decoded_packet).await;
            };
        } else {
            if let Ok(decoded_packet) = deserialize_packet::<ServerboundConfigPacket>(
                Default::default(),
                &mut Cursor::new(packet),
            ) {
                if let ServerboundConfigPacket::FinishConfiguration(_) = decoded_packet {
                    *self.in_game_state.lock().await = true;
                }

                self.write_serverbound_parsed(&decoded_packet).await;
            }
        }
    }
    async fn write_clientbound(&self, packet: &[u8]) {
        if *self.in_game_state.lock().await {
            if let Ok(decoded_packet) = deserialize_packet::<ClientboundGamePacket>(
                Default::default(),
                &mut Cursor::new(packet),
            ) {
                self.write_clientbound_parsed(&decoded_packet).await;
            };
        } else {
            if let Ok(decoded_packet) = deserialize_packet::<ClientboundConfigPacket>(
                Default::default(),
                &mut Cursor::new(packet),
            ) {
                self.write_clientbound_parsed(&decoded_packet).await;
            }
        }
    }
}

async fn proxy_conn(
    mut client_conn: Connection<ServerboundLoginPacket, ClientboundLoginPacket>,
) -> Result<(), Box<dyn Error>> {
    // resolve TARGET_ADDR
    let parsed_target_addr = ServerAddr::from_str(TARGET_ADDR).unwrap();
    let resolved_target_addr = resolve_address(&parsed_target_addr).await?;

    let mut server_conn = Connection::new(&resolved_target_addr).await?;

    let account = if ACCOUNT.contains('@') {
        Account::microsoft(ACCOUNT).await?
    } else {
        Account::offline(ACCOUNT)
    };
    println!("got account: {:?}", account);

    server_conn
        .write(
            Default::default(),
            ServerboundIntention {
                protocol_version: PROTOCOL_VERSION,
                hostname: parsed_target_addr.host,
                port: parsed_target_addr.port,
                intention: ClientIntention::Login,
            },
        )
        .await?;
    let server_conn = server_conn.login();

    // login
    let (server_conn, login_finished) = pass_through_login_state(server_conn, &account).await?;

    // give the client the login_finished
    info!("got the login_finished packet: {:?}", login_finished);

    client_conn
        .write(Default::default(), login_finished.without_opts())
        .await?;
    loop {
        let packet = client_conn.read(Default::default()).await?;
        if let ServerboundLoginPacket::LoginAcknowledged(_) = packet {
            break;
        }
    }
    let client_conn = client_conn.config();

    let original_logger = Logger::new().await;

    let mut listen_raw_reader = client_conn.reader.raw;
    let mut listen_raw_writer = client_conn.writer.raw;
    let mut target_raw_reader = server_conn.reader.raw;
    let mut target_raw_writer = server_conn.writer.raw;

    let logger = original_logger.clone();
    let copy_listen_to_target = tokio::spawn(async move {
        loop {
            let packet = match listen_raw_reader.read().await {
                Ok(p) => p,
                Err(e) => {
                    error!("Error reading packet from listen: {e}");
                    return;
                }
            };

            logger.write_serverbound(&packet).await;

            match target_raw_writer.write(&packet).await {
                Ok(_) => {}
                Err(e) => {
                    error!("Error writing packet to target: {e}");
                    return;
                }
            }
        }
    });

    // write to clientbound.txt in a separate task so it doesn't block receiving
    // packets
    let (clientbound_tx, mut clientbound_rx) = tokio::sync::mpsc::unbounded_channel::<Box<[u8]>>();
    let logger = original_logger.clone();
    let copy_clientbound_to_file = tokio::spawn(async move {
        loop {
            let Some(packet) = clientbound_rx.recv().await else {
                return;
            };

            // decode as a game packet
            logger.write_clientbound(&packet).await;
        }
    });

    let copy_remote_to_local = tokio::spawn(async move {
        loop {
            let packet = match target_raw_reader.read().await {
                Ok(p) => p,
                Err(e) => {
                    error!("Error reading packet from target: {e}");
                    return;
                }
            };

            clientbound_tx.send(packet.clone()).unwrap();

            match listen_raw_writer.write(&packet).await {
                Ok(_) => {}
                Err(e) => {
                    error!("Error writing packet to listen: {e}");
                    return;
                }
            }
        }
    });

    tokio::try_join!(
        copy_listen_to_target,
        copy_remote_to_local,
        copy_clientbound_to_file
    )?;

    Ok(())
}

async fn pass_through_login_state(
    mut server_conn: Connection<ClientboundLoginPacket, ServerboundLoginPacket>,
    account: &Account,
) -> eyre::Result<(
    Connection<ClientboundConfigPacket, ServerboundConfigPacket>,
    ClientboundLoginFinished,
)> {
    server_conn
        .write(Default::default(), account.hello_packet())
        .await?;
    let mut pending = PendingConnectionOpts::default();

    let res = loop {
        let packet = server_conn.read(Default::default()).await?;

        info!("got packet: {:?}", packet);

        match packet {
            ClientboundLoginPacket::Key(p) => {
                debug!("Got encryption request");

                let data = account.join_from_key_packet(p, None).await?;
                server_conn
                    .write(Default::default(), data.to_serverbound_key())
                    .await?;
                pending.set_encryption(data);
            }
            ClientboundLoginPacket::SetupCompression(p) => {
                debug!("Got compression request {:?}", p.compression_threshold);
                pending.set_compression_threshold(p.compression_threshold);
            }
            ClientboundLoginPacket::ApplyOptions(p) => {
                server_conn.apply_opts(&p.options, &pending);
            }
            ClientboundLoginPacket::LoginFinished(p) => {
                debug!(
                    "Got profile {:?}. handshake is finished and we're now switching to the configuration state",
                    p.game_profile
                );
                server_conn
                    .write(Default::default(), ServerboundLoginAcknowledged)
                    .await?;
                server_conn.apply_opts(&p.options, &pending);
                break (server_conn.config(), p);
            }
            ClientboundLoginPacket::LoginDisconnect(p) => {
                error!("Got disconnect {p:?}");
                bail!("Disconnected");
            }
            ClientboundLoginPacket::CustomQuery(p) => {
                debug!("Got custom query {:?}", p);
                // replying to custom query is done in
                // packet_handling::login::process_packet_events
            }
            ClientboundLoginPacket::CookieRequest(p) => {
                debug!("Got cookie request {:?}", p);

                server_conn
                    .write(
                        Default::default(),
                        packets::login::ServerboundCookieResponse {
                            key: p.key,
                            // cookies aren't implemented
                            payload: None,
                        },
                    )
                    .await?;
            }
        }
    };

    Ok(res)
}
