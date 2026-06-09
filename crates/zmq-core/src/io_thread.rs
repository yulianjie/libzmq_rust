use std::thread::{self, JoinHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::poller::{MioPoller, PollHandler, PollToken, PollEvents};
use crate::mailbox::Mailbox;
use crate::command::Command;

pub struct IoThread {
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    mailbox: Arc<Mailbox>,
}

impl IoThread {
    pub fn new(thread_id: usize) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let mailbox = Arc::new(Mailbox::new());
        let running_clone = running.clone();
        let mailbox_clone = mailbox.clone();

        let handle = thread::Builder::new()
            .name(format!("zmq-io-{}", thread_id))
            .spawn(move || {
                Self::run(running_clone, mailbox_clone);
            })
            .expect("Failed to spawn I/O thread");

        Self {
            running,
            handle: Some(handle),
            mailbox,
        }
    }

    fn run(running: Arc<AtomicBool>, mailbox: Arc<Mailbox>) {
        let mut poller = match MioPoller::new() {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("Failed to create poller: {}", e);
                return;
            }
        };

        while running.load(Ordering::Acquire) {
            while let Ok(cmd) = mailbox.try_recv() {
                if let Command::Stop = cmd {
                    running.store(false, Ordering::Release);
                    return;
                }
            }

            let mut handler = IoHandler;
            let _ = poller.wait(Some(Duration::from_millis(100)), &mut handler);
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Release);
        let _ = self.mailbox.send(Command::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }

    pub fn mailbox(&self) -> &Arc<Mailbox> {
        &self.mailbox
    }

    pub fn send_command(&self, cmd: Command) -> Result<(), String> {
        self.mailbox
            .send(cmd)
            .map_err(|e| format!("Failed to send command: {}", e))
    }
}

impl Drop for IoThread {
    fn drop(&mut self) {
        self.stop();
    }
}

struct IoHandler;

impl PollHandler for IoHandler {
    fn on_event(&mut self, _token: PollToken, _events: PollEvents) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_io_thread_start_stop() {
        let mut io_thread = IoThread::new(0);
        std::thread::sleep(Duration::from_millis(50));
        io_thread.stop();
    }

    #[test]
    fn test_io_thread_send_command() {
        let io_thread = IoThread::new(0);
        std::thread::sleep(Duration::from_millis(10));
        let result = io_thread.send_command(Command::Stop);
        assert!(result.is_ok());
    }
}
