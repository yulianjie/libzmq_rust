#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PipeId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeState {
    Active,
    Terminating,
    Terminated,
}

pub struct Pipe {
    id: PipeId,
    state: PipeState,
    hwm: i32,
    msgs_read: u64,
    msgs_written: u64,
}

impl Pipe {
    pub fn new(id: PipeId, hwm: i32) -> Self {
        Self {
            id,
            state: PipeState::Active,
            hwm,
            msgs_read: 0,
            msgs_written: 0,
        }
    }

    pub fn id(&self) -> PipeId {
        self.id
    }

    pub fn state(&self) -> PipeState {
        self.state
    }

    pub fn is_active(&self) -> bool {
        self.state == PipeState::Active
    }

    pub fn terminate(&mut self) {
        self.state = PipeState::Terminating;
    }

    pub fn mark_terminated(&mut self) {
        self.state = PipeState::Terminated;
    }

    pub fn hwm(&self) -> i32 {
        self.hwm
    }

    pub fn msgs_read(&self) -> u64 {
        self.msgs_read
    }

    pub fn msgs_written(&self) -> u64 {
        self.msgs_written
    }

    pub fn inc_msgs_read(&mut self) {
        self.msgs_read += 1;
    }

    pub fn inc_msgs_written(&mut self) {
        self.msgs_written += 1;
    }
}

pub struct PipeStore {
    pipes: slab::Slab<Pipe>,
}

impl PipeStore {
    pub fn new() -> Self {
        Self {
            pipes: slab::Slab::new(),
        }
    }

    pub fn insert(&mut self, hwm: i32) -> PipeId {
        let entry = self.pipes.vacant_entry();
        let id = PipeId(entry.key());
        entry.insert(Pipe::new(id, hwm));
        id
    }

    pub fn get(&self, id: PipeId) -> Option<&Pipe> {
        self.pipes.get(id.0)
    }

    pub fn get_mut(&mut self, id: PipeId) -> Option<&mut Pipe> {
        self.pipes.get_mut(id.0)
    }

    pub fn remove(&mut self, id: PipeId) -> Option<Pipe> {
        if self.pipes.contains(id.0) {
            Some(self.pipes.remove(id.0))
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        self.pipes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pipes.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (PipeId, &Pipe)> {
        self.pipes.iter().map(|(k, v)| (PipeId(k), v))
    }
}

impl Default for PipeStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pipe_creation() {
        let pipe = Pipe::new(PipeId(0), 1000);
        assert_eq!(pipe.id(), PipeId(0));
        assert!(pipe.is_active());
        assert_eq!(pipe.hwm(), 1000);
    }

    #[test]
    fn test_pipe_terminate() {
        let mut pipe = Pipe::new(PipeId(0), 1000);
        assert!(pipe.is_active());
        pipe.terminate();
        assert_eq!(pipe.state(), PipeState::Terminating);
        pipe.mark_terminated();
        assert_eq!(pipe.state(), PipeState::Terminated);
    }

    #[test]
    fn test_pipe_store() {
        let mut store = PipeStore::new();
        let id1 = store.insert(1000);
        let id2 = store.insert(2000);
        assert_ne!(id1, id2);
        assert_eq!(store.len(), 2);

        assert!(store.get(id1).is_some());
        assert!(store.get(id2).is_some());

        store.remove(id1);
        assert!(store.get(id1).is_none());
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn test_pipe_msg_counters() {
        let mut pipe = Pipe::new(PipeId(0), 1000);
        assert_eq!(pipe.msgs_read(), 0);
        assert_eq!(pipe.msgs_written(), 0);
        pipe.inc_msgs_read();
        pipe.inc_msgs_written();
        assert_eq!(pipe.msgs_read(), 1);
        assert_eq!(pipe.msgs_written(), 1);
    }
}
