use zmq_msg::Msg;
use crate::err::{ZmqError, ZmqResult};
use crate::pipe::PipeId;
use crate::options::Options;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Active,
    Pending,
    Terminating,
    Closed,
}

pub struct Session {
    state: SessionState,
    pipe_id: Option<PipeId>,
    options: Options,
    pending_msgs: Vec<Msg>,
    hwm: i32,
    msgs_read: u64,
    msgs_written: u64,
}

impl Session {
    pub fn new(options: Options) -> Self {
        let hwm = options.sndhwm;
        Self {
            state: SessionState::Active,
            pipe_id: None,
            options,
            pending_msgs: Vec::new(),
            hwm,
            msgs_read: 0,
            msgs_written: 0,
        }
    }

    pub fn attach(&mut self, pipe_id: PipeId) {
        self.pipe_id = Some(pipe_id);
        self.state = SessionState::Active;
    }

    pub fn detach(&mut self) {
        self.pipe_id = None;
        self.state = SessionState::Pending;
    }

    pub fn pipe_id(&self) -> Option<PipeId> {
        self.pipe_id
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn is_active(&self) -> bool {
        self.state == SessionState::Active
    }

    pub fn send_msg(&mut self, msg: Msg) -> ZmqResult<()> {
        if self.pipe_id.is_none() {
            return Err(ZmqError::EfsM);
        }

        if self.hwm > 0 && self.pending_msgs.len() >= self.hwm as usize {
            return Err(ZmqError::Eagain);
        }

        self.pending_msgs.push(msg);
        self.msgs_written += 1;
        Ok(())
    }

    pub fn recv_msg(&mut self) -> Option<Msg> {
        if self.pending_msgs.is_empty() {
            return None;
        }
        self.msgs_read += 1;
        Some(self.pending_msgs.remove(0))
    }

    pub fn has_msg(&self) -> bool {
        !self.pending_msgs.is_empty()
    }

    pub fn pending_count(&self) -> usize {
        self.pending_msgs.len()
    }

    pub fn terminate(&mut self) {
        self.state = SessionState::Terminating;
        self.pending_msgs.clear();
    }

    pub fn close(&mut self) {
        self.state = SessionState::Closed;
        self.pipe_id = None;
        self.pending_msgs.clear();
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn options_mut(&mut self) -> &mut Options {
        &mut self.options
    }

    pub fn msgs_read(&self) -> u64 {
        self.msgs_read
    }

    pub fn msgs_written(&self) -> u64 {
        self.msgs_written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_creation() {
        let session = Session::new(Options::default());
        assert_eq!(session.state(), SessionState::Active);
        assert!(session.pipe_id().is_none());
    }

    #[test]
    fn test_session_attach_detach() {
        let mut session = Session::new(Options::default());
        session.attach(PipeId(42));
        assert_eq!(session.pipe_id(), Some(PipeId(42)));
        assert!(session.is_active());

        session.detach();
        assert!(session.pipe_id().is_none());
        assert_eq!(session.state(), SessionState::Pending);
    }

    #[test]
    fn test_session_send_recv() {
        let mut session = Session::new(Options::default());
        session.attach(PipeId(1));

        let msg = Msg::from_bytes(b"test");
        session.send_msg(msg).unwrap();
        assert_eq!(session.pending_count(), 1);
        assert_eq!(session.msgs_written(), 1);

        let received = session.recv_msg().unwrap();
        assert_eq!(received.data(), b"test");
        assert_eq!(session.msgs_read(), 1);
    }

    #[test]
    fn test_session_hwm() {
        let mut opts = Options::default();
        opts.sndhwm = 2;
        let mut session = Session::new(opts);
        session.attach(PipeId(1));

        session.send_msg(Msg::from_bytes(b"1")).unwrap();
        session.send_msg(Msg::from_bytes(b"2")).unwrap();
        let result = session.send_msg(Msg::from_bytes(b"3"));
        assert!(result.is_err());
    }

    #[test]
    fn test_session_terminate() {
        let mut session = Session::new(Options::default());
        session.attach(PipeId(1));
        session.send_msg(Msg::from_bytes(b"test")).unwrap();
        
        session.terminate();
        assert_eq!(session.state(), SessionState::Terminating);
        assert_eq!(session.pending_count(), 0);
    }

    #[test]
    fn test_session_close() {
        let mut session = Session::new(Options::default());
        session.attach(PipeId(1));
        session.close();
        assert_eq!(session.state(), SessionState::Closed);
        assert!(session.pipe_id().is_none());
    }

    #[test]
    fn test_session_send_without_pipe() {
        let mut session = Session::new(Options::default());
        let msg = Msg::from_bytes(b"test");
        let result = session.send_msg(msg);
        assert!(result.is_err());
    }
}
