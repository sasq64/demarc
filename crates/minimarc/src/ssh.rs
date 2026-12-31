//! A shell on another computer, over ssh.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use russh::keys::ssh_key::LineEnding;
use russh::keys::ssh_key::private::Ed25519Keypair;
use russh::keys::{
    HashAlg, PrivateKey, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate, known_hosts,
};
use russh::client::AuthResult;
use russh::{ChannelMsg, MethodKind, client};
use tokio::sync::{mpsc, oneshot};

const PORT: u16 = 22;
const CONNECT_TIME: Duration = Duration::from_secs(15);
const KEEPALIVE: Duration = Duration::from_secs(30);
/// Output not yet shown; the server waits when there is more.
const EVENTS: usize = 16;
const TERM: &str = "xterm-256color";

/// Where the key and the known hosts are.
pub fn dir() -> PathBuf {
    crate::paths::playlist_dir().with_file_name("ssh")
}

/// `user@host` or `user@host:port`.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    user: String,
    host: String,
    port: u16,
}

impl std::str::FromStr for Target {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        let (user, host) = text.trim().rsplit_once('@').unwrap_or_default();
        let (host, port) = match host.strip_prefix('[').and_then(|h| h.split_once(']')) {
            Some((host, rest)) => (host, rest.strip_prefix(':')),
            None => match host.split_once(':') {
                // More than one is an IPv6 address.
                Some((name, port)) if !port.contains(':') => (name, Some(port)),
                _ => (host, None),
            },
        };
        if user.is_empty() || host.is_empty() {
            bail!("Write it as user@host");
        }
        Ok(Self {
            user: user.into(),
            host: host.into(),
            port: port.map_or(Ok(PORT), str::parse).context("Not a port")?,
        })
    }
}

pub enum Event {
    /// The host has not been seen before. This is its key's fingerprint; see [`Connection::trust`].
    Unknown(String),
    /// The shell is there.
    Open,
    Output(Vec<u8>),
    /// With what went wrong, if anything did.
    Closed(Option<String>),
}

/// Closed when dropped.
pub struct Connection {
    events: mpsc::Receiver<Event>,
    input: mpsc::UnboundedSender<Vec<u8>>,
    trust: Option<oneshot::Sender<()>>,
    _stop: oneshot::Sender<()>,
}

impl Connection {
    /// Connect to `target` for a shell of `size` columns and lines. The app's key and the
    /// known hosts are in `dir`. The key is tried before the `password`.
    pub fn open(target: Target, password: String, size: (u32, u32), dir: PathBuf) -> Self {
        let (events, received) = mpsc::channel(EVENTS);
        let (input, typed) = mpsc::unbounded_channel();
        let (trust, trusted) = oneshot::channel();
        let (stop, stopped) = oneshot::channel::<()>();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
            let runtime = match runtime {
                Ok(runtime) => runtime,
                Err(e) => {
                    let _ = events.blocking_send(Event::Closed(Some(e.to_string())));
                    return;
                }
            };
            runtime.block_on(async {
                let host = Host {
                    target: target.clone(),
                    known: dir.join("known_hosts"),
                    events: events.clone(),
                    trusted: Some(trusted),
                };
                let shell = shell(target, password, size, &dir, host, &events, typed);
                tokio::select! {
                    result = shell => {
                        let error = result.err().map(|e| format!("{e:#}"));
                        let _ = events.send(Event::Closed(error)).await;
                    }
                    _ = stopped => {}
                }
            });
            // A name still being looked up is not waited for.
            runtime.shutdown_background();
        });
        Self {
            events: received,
            input,
            trust: Some(trust),
            _stop: stop,
        }
    }

    pub fn poll(&mut self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    pub fn input(&self) -> mpsc::UnboundedSender<Vec<u8>> {
        self.input.clone()
    }

    /// Go on with an unknown host, and know it from now on.
    pub fn trust(&mut self) {
        if let Some(trust) = self.trust.take() {
            let _ = trust.send(());
        }
    }
}

struct Host {
    target: Target,
    known: PathBuf,
    events: mpsc::Sender<Event>,
    trusted: Option<oneshot::Receiver<()>>,
}

impl client::Handler for Host {
    type Error = anyhow::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            return Ok(false);
        };
        let Target { host, port, .. } = &self.target;
        let known = known_hosts::known_host_keys_path(host, *port, &self.known)?;
        if known.iter().any(|(_, known)| known.key_data() == key.key_data()) {
            return Ok(true);
        }
        if !known.is_empty() {
            bail!(
                "The key of {host} has changed, so this may be another computer. If it should \
                 have, remove the old one from {}",
                self.known.display()
            );
        }
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        self.events.send(Event::Unknown(fingerprint)).await?;
        self.trusted.take().context("asked twice")?.await?;
        known_hosts::learn_known_hosts_path(host, *port, key, &self.known)?;
        Ok(true)
    }
}

async fn shell(
    target: Target,
    password: String,
    (columns, lines): (u32, u32),
    dir: &Path,
    host: Host,
    events: &mpsc::Sender<Event>,
    mut typed: mpsc::UnboundedReceiver<Vec<u8>>,
) -> Result<()> {
    let key = Arc::new(key(dir)?);
    let address = (target.host.as_str(), target.port);
    let stream = within(tokio::net::TcpStream::connect(address)).await??;
    stream.set_nodelay(true)?;
    let mut config = client::Config::default();
    config.keepalive_interval = Some(KEEPALIVE);
    let mut session = client::connect_stream(Arc::new(config), stream, host).await?;

    let with_key = PrivateKeyWithHashAlg::new(key, None);
    let result = session.authenticate_publickey(&target.user, with_key).await?;
    if let AuthResult::Failure { remaining_methods, .. } = result {
        if !remaining_methods.contains(&MethodKind::Password) {
            bail!("The server takes no passwords, and the key below is not in its authorized_keys");
        }
        if password.is_empty() {
            bail!("The key below is not in the server's authorized_keys, and there is no password");
        }
        if !session.authenticate_password(&target.user, password).await?.success() {
            bail!("Wrong user or password");
        }
    }

    let mut channel = session.channel_open_session().await?;
    channel.request_pty(true, TERM, columns, lines, 0, 0, &[]).await?;
    channel.request_shell(true).await?;
    events.send(Event::Open).await?;
    loop {
        tokio::select! {
            bytes = typed.recv() => match bytes {
                Some(bytes) => channel.data_bytes(bytes).await?,
                None => return Ok(()),
            },
            message = channel.wait() => match message {
                Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
                    events.send(Event::Output(data.to_vec())).await?;
                }
                Some(ChannelMsg::Failure) => bail!("The server gave no shell"),
                Some(ChannelMsg::ExitStatus { .. } | ChannelMsg::ExitSignal { .. }) => return Ok(()),
                Some(ChannelMsg::Close) => return Ok(()),
                Some(_) => {}
                None => bail!("The connection was lost"),
            },
        }
    }
}

async fn within<T>(connecting: impl Future<Output = T>) -> Result<T> {
    let timeout = tokio::time::timeout(CONNECT_TIME, connecting).await;
    timeout.map_err(|_| anyhow!("No answer"))
}

/// The app's own key, made the first time.
fn key(dir: &Path) -> Result<PrivateKey> {
    let path = dir.join("id_ed25519");
    if path.exists() {
        return PrivateKey::read_openssh_file(&path)
            .with_context(|| format!("Could not read {}", path.display()));
    }
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|e| anyhow!("no random numbers: {e}"))?;
    let mut key = PrivateKey::from(Ed25519Keypair::from_seed(&seed));
    key.set_comment("minimarc");
    std::fs::create_dir_all(dir)?;
    key.write_openssh_file(&path, LineEnding::LF)
        .with_context(|| format!("Could not write {}", path.display()))?;
    Ok(key)
}

/// The line for the server's `authorized_keys`.
pub fn public_key(dir: &Path) -> Result<String> {
    let key: PublicKey = key(dir)?.public_key().clone();
    let line = key.to_openssh()?;
    tracing::info!("ssh key: {line}");
    Ok(line)
}

#[cfg(test)]
#[path = "tests/ssh_tests.rs"]
mod tests;
