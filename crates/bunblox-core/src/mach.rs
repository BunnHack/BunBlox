//! Bounded, single-process message model. Not a Darwin Mach IPC implementation.
use std::collections::{BTreeMap, VecDeque};

pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;
pub const MAX_QUEUED_MESSAGES: usize = 16;
pub const MAX_PORTS: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum PortError {
    UnknownPort,
    MessageTooLarge,
    QueueFull,
    Exhausted,
}

#[derive(Default)]
pub struct PortSpace {
    next: u32,
    ports: BTreeMap<u32, VecDeque<Vec<u8>>>,
}
impl PortSpace {
    pub fn allocate(&mut self) -> Result<u32, PortError> {
        if self.ports.len() >= MAX_PORTS {
            return Err(PortError::Exhausted);
        }
        let name = self.next.checked_add(1).ok_or(PortError::Exhausted)?;
        self.next = name;
        self.ports.insert(name, VecDeque::new());
        Ok(name)
    }
    pub fn destroy(&mut self, port: u32) -> Result<(), PortError> {
        self.ports
            .remove(&port)
            .map(|_| ())
            .ok_or(PortError::UnknownPort)
    }
    pub fn send(&mut self, port: u32, message: &[u8]) -> Result<(), PortError> {
        if message.len() > MAX_MESSAGE_BYTES {
            return Err(PortError::MessageTooLarge);
        }
        let queue = self.ports.get_mut(&port).ok_or(PortError::UnknownPort)?;
        if queue.len() >= MAX_QUEUED_MESSAGES {
            return Err(PortError::QueueFull);
        }
        queue.push_back(message.to_vec());
        Ok(())
    }
    pub fn receive(&mut self, port: u32) -> Result<Option<Vec<u8>>, PortError> {
        Ok(self
            .ports
            .get_mut(&port)
            .ok_or(PortError::UnknownPort)?
            .pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn messages_are_fifo_and_destroy_invalidates_names() {
        let mut ports = PortSpace::default();
        let p = ports.allocate().unwrap();
        ports.send(p, b"one").unwrap();
        ports.send(p, b"two").unwrap();
        assert_eq!(ports.receive(p).unwrap().unwrap(), b"one");
        assert_eq!(ports.receive(p).unwrap().unwrap(), b"two");
        assert_eq!(ports.receive(p), Ok(None));
        ports.destroy(p).unwrap();
        assert_eq!(ports.receive(p), Err(PortError::UnknownPort));
        assert_ne!(ports.allocate().unwrap(), p);
    }
    #[test]
    fn enforces_message_queue_and_port_limits() {
        let mut ports = PortSpace::default();
        let p = ports.allocate().unwrap();
        assert_eq!(
            ports.send(p, &vec![0; MAX_MESSAGE_BYTES + 1]),
            Err(PortError::MessageTooLarge)
        );
        for _ in 0..MAX_QUEUED_MESSAGES {
            ports.send(p, b"x").unwrap();
        }
        assert_eq!(ports.send(p, b"x"), Err(PortError::QueueFull));
        for _ in 1..MAX_PORTS {
            ports.allocate().unwrap();
        }
        assert_eq!(ports.allocate(), Err(PortError::Exhausted));
    }
}
