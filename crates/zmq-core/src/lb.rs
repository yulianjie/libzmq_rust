use crate::pipe::PipeId;

pub struct LoadBalancer {
    pipes: Vec<PipeId>,
    current: usize,
    active: usize,
    dropping: i32,
}

impl LoadBalancer {
    pub fn new() -> Self {
        Self {
            pipes: Vec::new(),
            current: 0,
            active: 0,
            dropping: 0,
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

    pub fn has_out(&self) -> bool {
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

    pub fn set_dropping(&mut self, dropping: i32) {
        self.dropping = dropping;
    }

    pub fn is_dropping(&self) -> bool {
        self.dropping > 0
    }

    pub fn dec_dropping(&mut self) {
        if self.dropping > 0 {
            self.dropping -= 1;
        }
    }

    pub fn len(&self) -> usize {
        self.pipes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pipes.is_empty()
    }
}

impl Default for LoadBalancer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lb_empty() {
        let lb = LoadBalancer::new();
        assert!(!lb.has_out());
        assert!(lb.current_pipe().is_none());
    }

    #[test]
    fn test_lb_round_robin() {
        let mut lb = LoadBalancer::new();
        lb.attach(PipeId(0));
        lb.attach(PipeId(1));
        lb.attach(PipeId(2));

        assert!(lb.has_out());
        assert_eq!(lb.current_pipe(), Some(PipeId(0)));
        lb.advance();
        assert_eq!(lb.current_pipe(), Some(PipeId(1)));
        lb.advance();
        assert_eq!(lb.current_pipe(), Some(PipeId(2)));
        lb.advance();
        assert_eq!(lb.current_pipe(), Some(PipeId(0)));
    }

    #[test]
    fn test_lb_terminated() {
        let mut lb = LoadBalancer::new();
        lb.attach(PipeId(0));
        lb.attach(PipeId(1));
        lb.terminated(PipeId(0));
        assert_eq!(lb.len(), 1);
        assert_eq!(lb.current_pipe(), Some(PipeId(1)));
    }

    #[test]
    fn test_lb_dropping() {
        let mut lb = LoadBalancer::new();
        lb.set_dropping(2);
        assert!(lb.is_dropping());
        lb.dec_dropping();
        assert!(lb.is_dropping());
        lb.dec_dropping();
        assert!(!lb.is_dropping());
    }
}
