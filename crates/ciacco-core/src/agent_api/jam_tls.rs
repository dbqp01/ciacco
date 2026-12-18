//! Experimental native TLS transport for the same-machine Jam guest only.
//! No configurable network bind, certificate generation, or guest discovery.
use super::{scoped_connection, AgentApiContext, ConnectionScope};
use crate::contracts::{CoreError, CoreResult};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::{watch, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::timeout;
use tokio_rustls::rustls::{
    crypto::ring,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    version, ServerConfig,
};
use tokio_rustls::TlsAcceptor;

const CONNECTION_LIMIT: usize = 8;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(4);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(4);
const LISTENER_TTL: Duration = Duration::from_secs(3600);

pub struct RunningJamTls {
    port: u16,
    shutdown: watch::Sender<bool>,
    task: Option<JoinHandle<CoreResult<()>>>,
}

impl RunningJamTls {
    pub fn address(&self) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.port)
    }

    pub async fn stop(mut self) {
        let _ = self.shutdown.send(true);
        if let Some(mut task) = self.task.take() {
            if timeout(Duration::from_secs(2), &mut task).await.is_err() {
                task.abort();
            }
        }
    }
}

impl Drop for RunningJamTls {
    fn drop(&mut self) {
        let _ = self.shutdown.send(true);
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

pub(crate) async fn spawn(
    ctx: AgentApiContext,
    certificate_der: Vec<u8>,
    private_pkcs8_der: Vec<u8>,
) -> CoreResult<RunningJamTls> {
    // Match the project's cached, audited classical TLS provider for this
    // loopback-only lab. A post-quantum provider is not part of this QA gate.
    #[allow(deprecated)]
    let provider = ring::default_provider();
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&version::TLS13])
        .map_err(|_| CoreError::Internal("TLS 1.3 not available".into()))?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(certificate_der)],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(private_pkcs8_der)),
        )
        .map_err(|_| CoreError::Conflict("Invalid Jam server certificate or key".into()))?;
    let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    let (shutdown, mut stop) = watch::channel(false);
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let task = tokio::spawn(async move {
        let slots = Arc::new(Semaphore::new(CONNECTION_LIMIT));
        let mut clients = JoinSet::new();
        let expires = tokio::time::sleep(LISTENER_TTL);
        tokio::pin!(expires);
        loop {
            tokio::select! {
                _ = &mut expires => break,
                _ = stop.changed() => break,
                _ = clients.join_next(), if !clients.is_empty() => {},
                connection = listener.accept() => {
                    let (stream, peer) = connection?;
                    if !peer.ip().is_loopback() { continue; }
                    let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else { continue; };
                    let tls = acceptor.clone();
                    let ctx = ctx.clone();
                    clients.spawn(async move {
                        let _slot = slot;
                        if let Ok(Ok(mut stream)) = timeout(HANDSHAKE_TIMEOUT, tls.accept(stream)).await {
                            let _ = timeout(
                                REQUEST_TIMEOUT,
                                scoped_connection(&mut stream, ctx, ConnectionScope::JamTls),
                            ).await;
                            let _ = timeout(Duration::from_secs(1), stream.shutdown()).await;
                        }
                    });
                }
            }
        }
        clients.shutdown().await;
        Ok(())
    });
    Ok(RunningJamTls {
        port,
        shutdown,
        task: Some(task),
    })
}
