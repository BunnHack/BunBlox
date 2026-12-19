#![cfg(unix)]
use bunblox_protocol::{read_message, write_message, Message};
use std::{
    fs,
    os::unix::{fs::PermissionsExt, net::UnixStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Runtime {
    directory: PathBuf,
    child: Option<Child>,
}
impl Runtime {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("bb-{}-{nonce}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        Self {
            directory,
            child: None,
        }
    }
    fn socket(&self) -> PathBuf {
        self.directory.join("gpu.sock")
    }
    fn start(&mut self) {
        self.child = Some(
            Command::new(env!("CARGO_BIN_EXE_gpu-host"))
                .arg("--socket")
                .arg(self.socket())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(
                self.child.as_mut().unwrap().try_wait().unwrap().is_none(),
                "daemon exited early"
            );
            // bind creates the path before listen is ready. A successful
            // connection, not path existence, is the readiness condition.
            match UnixStream::connect(self.socket()) {
                Ok(stream) => {
                    drop(stream);
                    break;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                    ) => {}
                Err(error) => panic!("daemon readiness connection failed: {error}"),
            }
            assert!(Instant::now() < deadline, "daemon readiness timeout");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = fs::remove_file(self.socket());
        let _ = fs::remove_dir(&self.directory);
    }
}

#[test]
fn daemon_handshake_rejects_bad_request_and_survives() {
    let mut runtime = Runtime::new();
    runtime.start();
    let mut bad = UnixStream::connect(runtime.socket()).unwrap();
    bad.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write_message(&mut bad, Message::BackendUnavailable).unwrap();
    assert!(read_message(&mut bad).is_err());
    for _ in 0..2 {
        let mut client = UnixStream::connect(runtime.socket()).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write_message(&mut client, Message::Hello).unwrap();
        assert_eq!(
            read_message(&mut client).unwrap(),
            Message::BackendUnavailable
        );
    }
    assert_eq!(
        fs::metadata(runtime.socket()).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn refuses_existing_paths_and_nonprivate_directory() {
    let runtime = Runtime::new();
    fs::write(runtime.socket(), b"do not replace").unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_gpu-host"))
        .arg("--socket")
        .arg(runtime.socket())
        .output()
        .unwrap();
    assert!(!status.status.success());
    assert_eq!(fs::read(runtime.socket()).unwrap(), b"do not replace");
    fs::remove_file(runtime.socket()).unwrap();
    fs::set_permissions(&runtime.directory, fs::Permissions::from_mode(0o755)).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_gpu-host"))
        .arg("--socket")
        .arg(runtime.socket())
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(!runtime.socket().exists());
}
