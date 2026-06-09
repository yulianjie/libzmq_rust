use crate::pipe::PipeId;

pub struct Distributor {
    pipes: Vec<PipeId>,
    matching: usize,
    #[allow(dead_code)]
    current: usize,
    more: bool,
    active: usize,
}

impl Distributor {
    pub fn new() -> Self {
        Self {
            pipes: Vec::new(),
            matching: 0,
            current: 0,
            more: false,
            active: 0,
        }
    }

    pub fn attach(&mut self, pipe_id: PipeId) {
        self.pipes.push(pipe_id);
        self.active += 1;
        self.matching += 1;
    }

    pub fn activated(&mut self, pipe_id: PipeId) {
        for (i, &pid) in self.pipes.iter().enumerate() {
            if pid == pipe_id && i >= self.active {
                self.pipes.swap(i, self.active);
                self.active += 1;
                self.matching += 1;
                break;
            }
        }
    }

    pub fn terminated(&mut self, pipe_id: PipeId) {
        for (i, &pid) in self.pipes.iter().enumerate() {
            if pid == pipe_id {
                if i < self.matching {
                    self.matching -= 1;
                    self.pipes.swap(i, self.matching);
                }
                if i < self.active {
                    self.active -= 1;
                    self.pipes.swap(i, self.active);
                }
                self.pipes.swap_remove(i);
                break;
            }
        }
    }

    pub fn match_pipe(&mut self, pipe_id: PipeId) {
        for (i, &pid) in self.pipes.iter().enumerate() {
            if pid == pipe_id && i >= self.matching {
                self.pipes.swap(i, self.matching);
                self.matching += 1;
                break;
            }
        }
    }

    pub fn unmatch_pipe(&mut self, pipe_id: PipeId) {
        for (i, &pid) in self.pipes.iter().enumerate() {
            if pid == pipe_id && i < self.matching {
                self.matching -= 1;
                self.pipes.swap(i, self.matching);
                break;
            }
        }
    }

    pub fn has_out(&self) -> bool {
        self.matching > 0
    }

    pub fn matching_pipes(&self) -> &[PipeId] {
        &self.pipes[..self.matching]
    }

    pub fn set_more(&mut self, more: bool) {
        self.more = more;
    }

    pub fn is_more(&self) -> bool {
        self.more
    }

    pub fn len(&self) -> usize {
        self.pipes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pipes.is_empty()
    }
}

impl Default for Distributor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dist_empty() {
        let dist = Distributor::new();
        assert!(!dist.has_out());
        assert!(dist.matching_pipes().is_empty());
    }

    #[test]
    fn test_dist_attach() {
        let mut dist = Distributor::new();
        dist.attach(PipeId(0));
        dist.attach(PipeId(1));
        assert_eq!(dist.len(), 2);
        assert_eq!(dist.matching_pipes().len(), 2);
    }

    #[test]
    fn test_dist_match_unmatch() {
        let mut dist = Distributor::new();
        dist.attach(PipeId(0));
        dist.attach(PipeId(1));
        assert_eq!(dist.matching_pipes().len(), 2);

        dist.unmatch_pipe(PipeId(0));
        assert_eq!(dist.matching_pipes().len(), 1);

        dist.match_pipe(PipeId(0));
        assert_eq!(dist.matching_pipes().len(), 2);
    }

    #[test]
    fn test_dist_terminated() {
        let mut dist = Distributor::new();
        dist.attach(PipeId(0));
        dist.attach(PipeId(1));
        dist.terminated(PipeId(0));
        assert_eq!(dist.len(), 1);
        assert_eq!(dist.matching_pipes().len(), 1);
    }
}
