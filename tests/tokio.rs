#![cfg(all(windows, feature = "tokio"))]

use std::io;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;
use uds_windows::tokio::{UnixListener, UnixStream};

#[tokio::test]
async fn repeated_accept_and_half_close() -> io::Result<()> {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<UnixListener>();
    assert_send_sync::<UnixStream>();

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("socket");
    let listener = UnixListener::bind(&path)?;
    assert_eq!(listener.local_addr()?.as_pathname(), Some(path.as_path()));

    timeout(Duration::from_secs(10), async {
        for _ in 0..2 {
            // Cancel a pending accept, including after a prior readiness event.
            assert!(timeout(Duration::from_millis(10), listener.accept())
                .await
                .is_err());
            let client_path = path.clone();
            let client = tokio::spawn(async move {
                let mut stream = UnixStream::connect(client_path).await?;
                stream.write_all(b"ping").await?;
                stream.shutdown().await?;
                let mut reply = [0; 4];
                stream.read_exact(&mut reply).await?;
                assert_eq!(&reply, b"pong");
                io::Result::Ok(())
            });
            let (mut stream, _) = listener.accept().await?;
            let mut request = Vec::new();
            stream.read_to_end(&mut request).await?;
            assert_eq!(request, b"ping");
            stream.write_all(b"pong").await?;
            client.await??;
        }
        io::Result::Ok(())
    })
    .await?
}

#[tokio::test]
async fn missing_listener_returns_error() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let connect = UnixStream::connect(dir.path().join("missing"));
    assert!(timeout(Duration::from_secs(5), connect).await?.is_err());
    Ok(())
}
