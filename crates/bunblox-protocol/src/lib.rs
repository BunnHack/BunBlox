//! Versioned, fixed-size diagnostic handshake. No GPU commands or handles yet.
use std::io::{self, Read, Write};

pub const VERSION: u16 = 1;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Message {
    Hello = 1,
    BackendUnavailable = 2,
}

pub fn write_message(mut writer: impl Write, message: Message) -> io::Result<()> {
    let mut bytes = [0; 8];
    bytes[..4].copy_from_slice(b"BBLX");
    bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&(message as u16).to_le_bytes());
    writer.write_all(&bytes)
}

pub fn read_message(mut reader: impl Read) -> io::Result<Message> {
    let mut bytes = [0; 8];
    reader.read_exact(&mut bytes)?;
    if &bytes[..4] != b"BBLX" || u16::from_le_bytes([bytes[4], bytes[5]]) != VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid BunBlox protocol magic/version",
        ));
    }
    match u16::from_le_bytes([bytes[6], bytes[7]]) {
        1 => Ok(Message::Hello),
        2 => Ok(Message::BackendUnavailable),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unknown message type",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        for message in [Message::Hello, Message::BackendUnavailable] {
            let mut bytes = Vec::new();
            write_message(&mut bytes, message).unwrap();
            assert_eq!(bytes.len(), 8);
            assert_eq!(read_message(bytes.as_slice()).unwrap(), message);
        }
    }
    #[test]
    fn rejects_malformed_frames() {
        let mut bytes = Vec::new();
        write_message(&mut bytes, Message::Hello).unwrap();
        for length in 0..8 {
            assert!(read_message(&bytes[..length]).is_err());
        }
        for position in [0, 4, 6] {
            let mut bad = bytes.clone();
            bad[position] = 255;
            assert!(read_message(bad.as_slice()).is_err());
        }
    }
}
