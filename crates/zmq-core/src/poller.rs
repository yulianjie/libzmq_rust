use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollEvents {
    bits: u8,
}

impl PollEvents {
    pub const EMPTY: Self = Self { bits: 0 };
    pub const READABLE: Self = Self { bits: 1 };
    pub const WRITABLE: Self = Self { bits: 2 };
    pub const ERROR: Self = Self { bits: 4 };

    pub fn new(readable: bool, writable: bool) -> Self {
        let mut bits = 0u8;
        if readable {
            bits |= 1;
        }
        if writable {
            bits |= 2;
        }
        Self { bits }
    }

    pub fn is_readable(&self) -> bool {
        self.bits & 1 != 0
    }

    pub fn is_writable(&self) -> bool {
        self.bits & 2 != 0
    }

    pub fn is_error(&self) -> bool {
        self.bits & 4 != 0
    }

    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }

    pub fn with_error(self) -> Self {
        Self {
            bits: self.bits | 4,
        }
    }
}

impl std::ops::BitOr for PollEvents {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self {
            bits: self.bits | rhs.bits,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PollToken(pub usize);

pub trait PollHandler {
    fn on_event(&mut self, token: PollToken, events: PollEvents);
}

pub struct MioPoller {
    poll: mio::Poll,
    waker: std::sync::Arc<mio::Waker>,
    entries: slab::Slab<PollEntry>,
    retired: Vec<PollToken>,
}

struct PollEntry {
    token: PollToken,
    interest: PollEvents,
}

const WAKER_TOKEN: usize = usize::MAX;

impl MioPoller {
    pub fn new() -> io::Result<Self> {
        let poll = mio::Poll::new()?;
        let waker = std::sync::Arc::new(mio::Waker::new(poll.registry(), mio::Token(WAKER_TOKEN))?);
        Ok(Self {
            poll,
            waker,
            entries: slab::Slab::new(),
            retired: Vec::new(),
        })
    }

    pub fn waker(&self) -> std::sync::Arc<mio::Waker> {
        self.waker.clone()
    }

    pub fn add_fd(
        &mut self,
        fd: &mut dyn mio::event::Source,
        events: PollEvents,
    ) -> io::Result<PollToken> {
        let key = self.entries.insert(PollEntry {
            token: PollToken(0),
            interest: events,
        });
        let token = PollToken(key);
        self.entries[key].token = token;

        let interest = Self::to_mio_interest(events);
        self.poll
            .registry()
            .register(fd, mio::Token(key), interest)?;

        Ok(token)
    }

    pub fn set_pollin(&mut self, token: PollToken) {
        if let Some(entry) = self.entries.get_mut(token.0) {
            entry.interest = entry.interest | PollEvents::READABLE;
        }
    }

    pub fn set_pollout(&mut self, token: PollToken) {
        if let Some(entry) = self.entries.get_mut(token.0) {
            entry.interest = entry.interest | PollEvents::WRITABLE;
        }
    }

    pub fn remove_fd(&mut self, fd: &mut dyn mio::event::Source, token: PollToken) -> io::Result<()> {
        self.poll.registry().deregister(fd)?;
        self.retired.push(token);
        Ok(())
    }

    pub fn wait<H: PollHandler>(&mut self, timeout: Option<std::time::Duration>, handler: &mut H) -> io::Result<()> {
        let mut events = mio::Events::with_capacity(256);
        self.poll.poll(&mut events, timeout)?;

        for event in events.iter() {
            let token = event.token().0;
            if token == WAKER_TOKEN {
                continue;
            }

            let mut poll_events = PollEvents::EMPTY;
            if event.is_readable() || event.is_read_closed() {
                poll_events = poll_events | PollEvents::READABLE;
            }
            if event.is_writable() || event.is_write_closed() {
                poll_events = poll_events | PollEvents::WRITABLE;
            }
            if event.is_error() {
                poll_events = poll_events.with_error();
            }

            handler.on_event(PollToken(token), poll_events);
        }

        for token in self.retired.drain(..) {
            self.entries.remove(token.0);
        }

        Ok(())
    }

    fn to_mio_interest(events: PollEvents) -> mio::Interest {
        if events.is_readable() && events.is_writable() {
            mio::Interest::READABLE | mio::Interest::WRITABLE
        } else if events.is_readable() {
            mio::Interest::READABLE
        } else if events.is_writable() {
            mio::Interest::WRITABLE
        } else {
            mio::Interest::READABLE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_poll_events() {
        let events = PollEvents::new(true, false);
        assert!(events.is_readable());
        assert!(!events.is_writable());
        assert!(!events.is_error());

        let events = PollEvents::new(false, true);
        assert!(!events.is_readable());
        assert!(events.is_writable());

        let combined = PollEvents::READABLE | PollEvents::WRITABLE;
        assert!(combined.is_readable());
        assert!(combined.is_writable());
    }

    #[test]
    fn test_poller_creation() {
        let poller = MioPoller::new();
        assert!(poller.is_ok());
    }

    struct TestHandler {
        events: Vec<(PollToken, PollEvents)>,
    }

    impl PollHandler for TestHandler {
        fn on_event(&mut self, token: PollToken, events: PollEvents) {
            self.events.push((token, events));
        }
    }

    #[test]
    fn test_poller_timeout() {
        let mut poller = MioPoller::new().unwrap();
        let mut handler = TestHandler {
            events: Vec::new(),
        };
        let result = poller.wait(Some(std::time::Duration::from_millis(1)), &mut handler);
        assert!(result.is_ok());
        assert!(handler.events.is_empty());
    }
}
