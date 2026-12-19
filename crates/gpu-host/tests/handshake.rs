#![cfg(unix)]
use bunblox_protocol::{read_message, write_message, Message};
use std::{os::unix::net::UnixStream, time::Duration};

#[test]
fn socket_pair_reports_backend_unavailable() {
    let (mut client, mut server) = UnixStream::pair().unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    server
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let worker = std::thread::spawn(move || {
        assert_eq!(read_message(&mut server).unwrap(), Message::Hello);
        write_message(&mut server, Message::BackendUnavailable).unwrap();
    });
    write_message(&mut client, Message::Hello).unwrap();
    assert_eq!(
        read_message(&mut client).unwrap(),
        Message::BackendUnavailable
    );
    worker.join().unwrap();
}
