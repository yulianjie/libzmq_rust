use crossbeam_channel::{Sender, Receiver, bounded, unbounded};
use crate::command::Command;

#[derive(Debug)]
pub struct Mailbox {
    sender: Sender<Command>,
    receiver: Receiver<Command>,
}

impl Mailbox {
    pub fn new() -> Self {
        let (sender, receiver) = unbounded();
        Self { sender, receiver }
    }

    pub fn with_capacity(cap: usize) -> Self {
        let (sender, receiver) = bounded(cap);
        Self { sender, receiver }
    }

    pub fn send(&self, cmd: Command) -> Result<(), crossbeam_channel::SendError<Command>> {
        self.sender.send(cmd)
    }

    pub fn recv(&self) -> Result<Command, crossbeam_channel::RecvError> {
        self.receiver.recv()
    }

    pub fn try_recv(&self) -> Result<Command, crossbeam_channel::TryRecvError> {
        self.receiver.try_recv()
    }

    pub fn recv_timeout(
        &self,
        timeout: std::time::Duration,
    ) -> Result<Command, crossbeam_channel::RecvTimeoutError> {
        self.receiver.recv_timeout(timeout)
    }

    pub fn sender(&self) -> Sender<Command> {
        self.sender.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.receiver.is_empty()
    }

    pub fn len(&self) -> usize {
        self.receiver.len()
    }
}

impl Default for Mailbox {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mailbox_send_recv() {
        let mb = Mailbox::new();
        mb.send(Command::Stop).unwrap();
        let cmd = mb.recv().unwrap();
        assert!(matches!(cmd, Command::Stop));
    }

    #[test]
    fn test_mailbox_try_recv_empty() {
        let mb = Mailbox::new();
        assert!(mb.try_recv().is_err());
    }

    #[test]
    fn test_mailbox_multiple_commands() {
        let mb = Mailbox::new();
        mb.send(Command::Stop).unwrap();
        mb.send(Command::ActivateRead).unwrap();
        mb.send(Command::ActivateWrite { msgs_read: 42 }).unwrap();

        assert!(matches!(mb.recv().unwrap(), Command::Stop));
        assert!(matches!(mb.recv().unwrap(), Command::ActivateRead));
        if let Command::ActivateWrite { msgs_read } = mb.recv().unwrap() {
            assert_eq!(msgs_read, 42);
        } else {
            panic!("Expected ActivateWrite");
        }
    }

    #[test]
    fn test_mailbox_threaded() {
        let mb = Mailbox::new();
        let sender = mb.sender();

        let handle = std::thread::spawn(move || {
            for i in 0..100 {
                sender.send(Command::ActivateWrite { msgs_read: i }).unwrap();
            }
        });

        for i in 0..100 {
            if let Command::ActivateWrite { msgs_read } = mb.recv().unwrap() {
                assert_eq!(msgs_read, i);
            }
        }

        handle.join().unwrap();
    }
}
