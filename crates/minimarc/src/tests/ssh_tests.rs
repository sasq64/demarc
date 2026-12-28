use super::*;
use russh::keys::ssh_key::private::KeypairData;
use russh::server::{self, Auth, Msg, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId, Pty};
use std::time::Instant;

const SIZE: (u32, u32) = (50, 25);

#[test]
fn a_target_has_a_user_a_host_and_maybe_a_port() {
    let target = |user: &str, host: &str, port| Target {
        user: user.into(),
        host: host.into(),
        port,
    };
    assert_eq!("me@pc".parse::<Target>().unwrap(), target("me", "pc", 22));
    assert_eq!(" me@pc:2222 ".parse::<Target>().unwrap(), target("me", "pc", 2222));
    assert_eq!("me@fe80::1".parse::<Target>().unwrap(), target("me", "fe80::1", 22));
    assert_eq!("me@[::1]:23".parse::<Target>().unwrap(), target("me", "::1", 23));
    for wrong in ["", "pc", "@pc", "me@", "me@pc:x"] {
        assert!(wrong.parse::<Target>().is_err(), "{wrong}");
    }
}

/// Says the size it was asked for, and then what it is sent. `x` ends it.
struct Server;

impl server::Handler for Server {
    type Error = russh::Error;

    async fn auth_publickey(&mut self, _: &str, _: VerifiedPublicKey<'_>) -> Result<Auth, Self::Error> {
        Ok(Auth::reject())
    }

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        Ok(match (user, password) {
            ("me", "secret") => Auth::Accept,
            _ => Auth::reject(),
        })
    }

    async fn channel_open_session(
        &mut self,
        _: Channel<Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        term: &str,
        columns: u32,
        lines: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        session.data(channel, format!("{term} {columns}x{lines};").into_bytes())
    }

    async fn shell_request(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }

    async fn data(&mut self, channel: ChannelId, data: &[u8], session: &mut Session) -> Result<(), Self::Error> {
        if data == b"x" {
            session.exit_status_request(channel, 0)?;
            return session.close(channel);
        }
        session.data(channel, data.to_vec())
    }
}

/// Serve on a port of its own, with the key made of `seed`.
fn serve(listener: std::net::TcpListener, seed: u8, methods: &[MethodKind]) {
    let key = KeypairData::from(Ed25519Keypair::from_seed(&[seed; 32]));
    let mut config = server::Config::default();
    config.keys = vec![PrivateKey::new(key, "").unwrap()];
    config.auth_rejection_time = Duration::ZERO;
    config.methods = methods.into();
    let config = Arc::new(config);
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            listener.set_nonblocking(true).unwrap();
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            while let Ok((stream, _)) = listener.accept().await {
                if let Ok(session) = server::run_stream(config.clone(), stream, Server).await {
                    tokio::spawn(session);
                }
            }
        });
    });
}

fn next(connection: &mut Connection) -> Event {
    let began = Instant::now();
    loop {
        if let Some(event) = connection.poll() {
            return event;
        }
        assert!(began.elapsed() < Duration::from_secs(20), "nothing came");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn output(connection: &mut Connection, wanted: &str) {
    let mut all = Vec::new();
    while !all.ends_with(wanted.as_bytes()) {
        match next(connection) {
            Event::Output(bytes) => all.extend(bytes),
            _ => panic!("no output"),
        }
    }
}

#[test]
fn a_shell_opens_once_the_host_is_trusted() {
    let dir = tempfile::tempdir().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    serve(listener, 1, &[MethodKind::PublicKey, MethodKind::Password]);
    let open = |password: &str, port| {
        let target = format!("me@127.0.0.1:{port}").parse().unwrap();
        Connection::open(target, password.into(), SIZE, dir.path().into())
    };

    let mut first = open("secret", port);
    let Event::Unknown(fingerprint) = next(&mut first) else {
        panic!("not asked");
    };
    assert!(fingerprint.starts_with("SHA256:"));
    std::thread::sleep(Duration::from_millis(50));
    assert!(first.poll().is_none());
    first.trust();
    assert!(matches!(next(&mut first), Event::Open));
    output(&mut first, "xterm-256color 50x25;");
    first.input().send(b"hello".to_vec()).unwrap();
    output(&mut first, "hello");
    first.input().send(b"x".to_vec()).unwrap();
    assert!(matches!(next(&mut first), Event::Closed(None)));

    // It is known now.
    let mut second = open("wrong", port);
    assert!(matches!(next(&mut second), Event::Closed(Some(e)) if e.contains("password")));
    let mut third = open("", port);
    assert!(matches!(next(&mut third), Event::Closed(Some(e)) if e.contains("authorized_keys")));

    // Another key on the same port.
    let known = dir.path().join("known_hosts");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let other = listener.local_addr().unwrap().port();
    serve(listener, 2, &[MethodKind::PublicKey]);
    let hosts = std::fs::read_to_string(&known).unwrap();
    std::fs::write(&known, hosts.replace(&port.to_string(), &other.to_string())).unwrap();
    let mut changed = open("secret", other);
    assert!(matches!(next(&mut changed), Event::Closed(Some(e)) if e.contains("has changed")));

    // That one takes keys only.
    std::fs::remove_file(&known).unwrap();
    let mut keys_only = open("secret", other);
    assert!(matches!(next(&mut keys_only), Event::Unknown(_)));
    keys_only.trust();
    assert!(matches!(next(&mut keys_only), Event::Closed(Some(e)) if e.contains("takes no passwords")));
}

#[test]
fn the_key_is_made_once_and_is_private() {
    let dir = tempfile::tempdir().unwrap();
    let key = public_key(dir.path()).unwrap();
    assert!(key.starts_with("ssh-ed25519 ") && key.ends_with(" minimarc"));
    assert_eq!(public_key(dir.path()).unwrap(), key);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file = std::fs::metadata(dir.path().join("id_ed25519")).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
    }
}
