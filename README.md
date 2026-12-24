# uds_windows

Forked from https://github.com/Azure/mio-uds-windows.

A library for integrating Unix domain sockets on Windows. Similar to the
standard library's [support for Unix sockets][std].

## Structure

Most of the exported types in `uds_windows` are analogous to the Unix-specific
types in [std], but have been adapted for Windows.

Two "extension" traits, `UnixListenerExt` and `UnixStreamExt`, and their
implementations, were adapted from their TCP counterparts in the [miow] library.

## Using sockets with Tokio

Enable the optional `tokio` feature for asynchronous Unix domain sockets.
The example uses Tokio's `macros`, `rt`, and `io-util` features.

```toml
[dependencies]
uds_windows = { version = "1", features = ["tokio"] }
tokio = { version = "1", features = ["macros", "rt", "io-util"] }
```

```rust
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uds_windows::tokio::{UnixListener, UnixStream};

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let listener = UnixListener::bind("example.sock")?;
    let ((mut server, _), mut client) =
        tokio::try_join!(listener.accept(), UnixStream::connect("example.sock"))?;

    client.write_all(b"hello").await?;
    client.shutdown().await?;
    let mut message = String::new();
    server.read_to_string(&mut message).await?;
    assert_eq!(message, "hello");
    drop(listener);
    std::fs::remove_file("example.sock")?;
    Ok(())
}
```

The async types use Tokio's Windows I/O driver. Streams implement `AsyncRead`
and `AsyncWrite`. Both types implement `Send` and `Sync` and can take ownership
of an existing synchronous socket through `from_std`, which enables nonblocking
mode. Create them inside a runtime with I/O enabled.

The top-level `uds_windows::UnixListener` and `uds_windows::UnixStream` keep
their synchronous API and block by default.

## Windows support for Unix domain sockets

Support for Unix domain sockets was introduced in Windows 10
[Insider Build 17063][af-unix-preview]. It became generally available in version
1809 (aka the October 2018 Update), and in Windows Server 1809/2019.

[af-unix-preview]: https://devblogs.microsoft.com/commandline/af_unix-comes-to-windows/
[miow]: https://github.com/yoshuawuyts/miow
[std]: https://doc.rust-lang.org/std/os/unix/net/

## License

This project is licensed under the MIT license ([LICENSE](LICENSE) or
https://opensource.org/license/mit).
