//! Diagnostic socket server; deliberately has no rendering backend.
use bunblox_protocol::{read_message, write_message, Message};
use std::{env, io, path::PathBuf, time::Duration};

#[cfg(unix)]
fn serve(path: PathBuf) -> io::Result<()> {
    use std::os::unix::{fs::PermissionsExt, net::UnixListener};
    // Require a pre-created private directory. Never unlink an existing path.
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("missing socket directory"))?;
    let metadata = std::fs::symlink_metadata(parent)?;
    if !path.is_absolute() || !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::other(
            "socket must be in an absolute, private (0700) directory",
        ));
    }
    let listener = UnixListener::bind(&path)?;
    struct SocketGuard(PathBuf);
    impl Drop for SocketGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _guard = SocketGuard(path.clone());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    eprintln!(
        "BunBlox gpu-host: diagnostic-only; no Vulkan/Metal backend. Listening at {}",
        path.display()
    );
    // Sequential and bounded by timeouts; not a production multi-client broker.
    for stream in listener.incoming() {
        let result = (|| -> io::Result<()> {
            let mut stream = stream?;
            stream.set_read_timeout(Some(Duration::from_secs(2)))?;
            stream.set_write_timeout(Some(Duration::from_secs(2)))?;
            if read_message(&mut stream)? != Message::Hello {
                return Err(io::Error::other("expected Hello"));
            }
            write_message(&mut stream, Message::BackendUnavailable)
        })();
        if let Err(error) = result {
            eprintln!("gpu-host: {error}");
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn serve(_: PathBuf) -> io::Result<()> {
    Err(io::Error::other("Unix sockets required"))
}

fn main() -> std::process::ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 2 || args[0] != "--socket" {
        eprintln!("Usage: gpu-host --socket /private/directory/gpu.sock");
        return std::process::ExitCode::from(2);
    }
    match serve(PathBuf::from(&args[1])) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("gpu-host: {error}");
            std::process::ExitCode::from(1)
        }
    }
}
