use crate::pipe::PipeId;

pub struct FairQueue {
    pipes: Vec<PipeId>,
    current: usize,
    active: usize,
}

impl FairQueue {
    pub fn new() -> Self {
        Self {
            pipes: Vec::new(),
            current: 0,
            active: 0,
        }
    }

    pub fn attach(&mut self, pipe_id: PipeId) {
        self.pipes.push(pipe_id);
        self.active += 1;
    }

    pub fn activated(&mut self, pipe_id: PipeId) {
        for (i, &pid) in self.pipes.iter().enumerate() {
            if pid == pipe_id && i >= self.active {
                self.pipes.swap(i, self.active);
                self.active += 1;
                break;
            }
        }
    }

    pub fn terminated(&mut self, pipe_id: PipeId) {
        for (i, &pid) in self.pipes.iter().enumerate() {
            if pid == pipe_id {
                if i < self.active {
                    self.active -= 1;
                    if i != self.active {
                        self.pipes.swap(i, self.active);
                    }
                    if self.current > 0 && self.current == self.active + 1 {
                        self.current = 0;
                    }
                    self.pipes.swap_remove(self.active);
                } else {
                    self.pipes.swap_remove(i);
                }
                break;
            }
        }
    }

    pub fn has_in(&self) -> bool {
        self.active > 0
    }

    pub fn current_pipe(&self) -> Option<PipeId> {
        if self.active == 0 {
            return None;
        }
        Some(self.pipes[self.current])
    }

    pub fn advance(&mut self) {
        if self.active > 0 {
            self.current = (self.current + 1) % self.active;
        }
    }

    pub fn len(&self) -> usize {
        self.pipes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pipes.is_empty()
    }
}

impl Default for FairQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fq_empty() {
        let fq = FairQueue::new();
        assert!(!fq.has_in());
        assert!(fq.current_pipe().is_none());
    }

    #[test]
    fn test_fq_attach_and_rotate() {
        let mut fq = FairQueue::new();
        fq.attach(PipeId(0));
        fq.attach(PipeId(1));
        fq.attach(PipeId(2));

        assert!(fq.has_in());
        assert_eq!(fq.current_pipe(), Some(PipeId(0)));
        fq.advance();
        assert_eq!(fq.current_pipe(), Some(PipeId(1)));
        fq.advance();
        assert_eq!(fq.current_pipe(), Some(PipeId(2)));
        fq.advance();
        assert_eq!(fq.current_pipe(), Some(PipeId(0)));
    }

    #[test]
    fn test_fq_terminated() {
        let mut fq = FairQueue::new();
        fq.attach(PipeId(0));
        fq.attach(PipeId(1));
        fq.terminated(PipeId(0));
        assert_eq!(fq.len(), 1);
        assert_eq!(fq.current_pipe(), Some(PipeId(1)));
    }
}
