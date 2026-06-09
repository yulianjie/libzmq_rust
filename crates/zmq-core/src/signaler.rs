use std::sync::Arc;

pub struct Signaler {
    waker: Arc<mio::Waker>,
}

impl Signaler {
    pub fn new(waker: Arc<mio::Waker>) -> Self {
        Self { waker }
    }

    pub fn signal(&self) {
        let _ = self.waker.wake();
    }
}

impl Clone for Signaler {
    fn clone(&self) -> Self {
        Self {
            waker: self.waker.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_signaler_clone() {
        let poll = mio::Poll::new().unwrap();
        let waker = Arc::new(mio::Waker::new(poll.registry(), mio::Token(0)).unwrap());
        let signaler = Signaler::new(waker);
        let _signaler2 = signaler.clone();
    }
}
