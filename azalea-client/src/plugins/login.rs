#[cfg(feature = "online-mode")]
use azalea_auth::sessionserver::ClientSessionServerError;
use azalea_crypto::key_exchange::{
    IvGenerator, IvPair, PublicKey, PublicPeerInfo, SessionKeyExchange, SessionKeys,
};
use azalea_protocol::{
    connect::Proxy,
    packets::{
        PROTOCOL_VERSION,
        login::{ClientboundKey, ServerboundCustomQueryAnswer, ServerboundKey},
    },
};
use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_tasks::{IoTaskPool, Task, futures_lite::future};
use thiserror::Error;
use tracing::{debug, error, trace, warn};

use super::{
    connection::RawConnection,
    packet::login::{ReceiveCustomQueryEvent, ReceiveKeyEvent, SendLoginPacketEvent},
};
use crate::{account::Account, join::ConnectOpts};

/// Some systems that run during the `login` state.
pub struct LoginPlugin;
impl Plugin for LoginPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(handle_receive_hello_event)
            .add_systems(Update, (poll_auth_task, reply_to_custom_queries));
    }
}

fn handle_receive_hello_event(
    receive_hello: On<ReceiveKeyEvent>,
    mut commands: Commands,
    query: Query<&ConnectOpts>,
) {
    let task_pool = IoTaskPool::get();

    let account = receive_hello.account.clone();
    let packet = receive_hello.packet.clone();
    let client = receive_hello.entity;

    // we store the auth proxy in the ConnectOpts component to make it easily
    // configurable. that component should've definitely been inserted by now,
    // but if it somehow wasn't then we should let the user know.
    let connect_opts = if let Ok(opts) = query.get(client) {
        opts.sessionserver_proxy.clone()
    } else {
        warn!("ConnectOpts component missing on a client ({client}) that got ReceiveHelloEvent");
        None
    };

    let task = task_pool.spawn(async { auth_with_account(account, packet, connect_opts).await });
    commands.entity(client).insert(AuthTask(task));
}

/// A marker component on our clients that indicates that the server is
/// online-mode and the client has authenticated their join with Mojang.
#[derive(Component)]
pub struct IsAuthenticated;

pub fn poll_auth_task(
    mut commands: Commands,
    mut query: Query<(Entity, &mut AuthTask, &mut RawConnection)>,
) {
    for (entity, mut auth_task, mut raw_conn) in query.iter_mut() {
        if let Some(poll_res) = future::block_on(future::poll_once(&mut auth_task.0)) {
            debug!("Finished auth");
            commands
                .entity(entity)
                .remove::<AuthTask>()
                .insert(IsAuthenticated);
            match poll_res {
                Ok(res) => {
                    send_keys(&mut raw_conn, res.session_keys, res.iv_seeds, res.signature);
                }
                Err(err) => {
                    error!("Error during authentication: {err:?}");
                }
            }
        }
    }
}
fn send_keys(
    raw_conn: &mut RawConnection,
    session_keys: SessionKeys,
    iv_seeds: IvPair,
    signature: [u8; 32],
) {
    let key_bytes = session_keys.peer_client.public_key.to_bytes().into();

    raw_conn.pending_opts.encryption = Some(Box::new((session_keys, iv_seeds)));

    let packet = ServerboundKey {
        key_bytes,
        encrypted_challenge: signature.into(),
    };

    if let Err(e) = raw_conn.write(Default::default(), packet) {
        error!("Error sending key packet: {e:?}");
    }
}

#[derive(Component)]
pub struct AuthTask(Task<Result<AuthWithAccountResponse, AuthWithAccountError>>);

#[derive(Debug, Error)]
pub enum AuthWithAccountError {
    #[error("Failed to encrypt the challenge from the server for {0:?}")]
    Encryption(ClientboundKey),
    #[cfg(feature = "online-mode")]
    #[error("{0}")]
    SessionServer(#[from] ClientSessionServerError),
    #[cfg(feature = "online-mode")]
    #[error("Couldn't refresh access token: {0}")]
    Auth(#[from] azalea_auth::AuthError),
}

pub struct AuthWithAccountResponse {
    pub session_keys: SessionKeys,
    pub iv_seeds: IvPair,
    pub signature: [u8; 32],
}

pub fn key_exchange_data(
    username: &str,
    packet: &ClientboundKey,
) -> Option<AuthWithAccountResponse> {
    let session_key_exchange = SessionKeyExchange::new_client_side(
        username,
        PROTOCOL_VERSION,
        packet.salt,
        packet.should_authenticate,
    );
    let public_key_bytes = packet.server_key.bytes.as_slice();
    let public_key_bytes = <[u8; 32]>::try_from(public_key_bytes).ok()?;
    let session_keys = session_key_exchange.create_session_keys(PublicPeerInfo {
        public_key: PublicKey::from(public_key_bytes),
        name: packet.server_id.clone(),
    });
    let signature = session_keys.integrity_digest();
    let pending_iv_seeds = IvGenerator::new(&signature).generate_pair();

    Some(AuthWithAccountResponse {
        session_keys,
        iv_seeds: pending_iv_seeds,
        signature,
    })
}

pub async fn auth_with_account(
    account: Account,
    packet: ClientboundKey,
    proxy: Option<Proxy>,
) -> Result<AuthWithAccountResponse, AuthWithAccountError> {
    let Some(return_data) = key_exchange_data(account.username(), &packet) else {
        return Err(AuthWithAccountError::Encryption(packet));
    };

    if !packet.should_authenticate
        || account.access_token().is_none()
        || cfg!(not(feature = "online-mode"))
    {
        return Ok(return_data);
    }

    // keep track of the number of times we tried authenticating so we can
    // give up after too many
    let mut attempts: usize = 1;

    let proxy = proxy.map(Proxy::into);

    while let Err(err) = {
        let proxy = proxy.clone();
        // this is necessary since reqwest usually depends on tokio and
        // we're using `futures` here
        async_compat::Compat::new(async {
            account
                .join(&return_data.session_keys.keys_auth_digest(), proxy)
                .await
        })
        .await
    } {
        if attempts >= 2 {
            // if this is the second attempt and we failed
            // both times, give up
            return Err(err.into());
        }
        type E = ClientSessionServerError;
        if matches!(err, E::InvalidSession | E::ForbiddenOperation) {
            // uh oh, we got an invalid session and have
            // to reauthenticate now
            async_compat::Compat::new(account.refresh()).await?;
        } else {
            return Err(err.into());
        }
        attempts += 1;
    }

    Ok(return_data)
}

pub fn reply_to_custom_queries(
    mut commands: Commands,
    mut events: MessageReader<ReceiveCustomQueryEvent>,
) {
    for event in events.read() {
        trace!("Maybe replying to custom query: {event:?}");
        if event.disabled {
            continue;
        }

        commands.trigger(SendLoginPacketEvent::new(
            event.entity,
            ServerboundCustomQueryAnswer {
                transaction_id: event.packet.transaction_id,
                data: None,
            },
        ));
    }
}
