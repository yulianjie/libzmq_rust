const YQUEUE_GRANULARITY: usize = 1024;

pub struct YQueue<T> {
    chunks: Vec<Vec<Option<T>>>,
    begin_chunk: usize,
    begin_pos: usize,
    back_chunk: usize,
    back_pos: usize,
    spare_chunk: Option<Vec<Option<T>>>,
}

impl<T> YQueue<T> {
    pub fn new() -> Self {
        let chunk = Self::alloc_chunk();
        Self {
            chunks: vec![chunk],
            begin_chunk: 0,
            begin_pos: 0,
            back_chunk: 0,
            back_pos: 0,
            spare_chunk: None,
        }
    }

    fn alloc_chunk() -> Vec<Option<T>> {
        let mut v = Vec::with_capacity(YQUEUE_GRANULARITY);
        for _ in 0..YQUEUE_GRANULARITY {
            v.push(None);
        }
        v
    }

    pub fn front(&self) -> &T {
        self.chunks[self.begin_chunk][self.begin_pos]
            .as_ref()
            .unwrap()
    }

    pub fn front_mut(&mut self) -> &mut T {
        self.chunks[self.begin_chunk][self.begin_pos]
            .as_mut()
            .unwrap()
    }

    pub fn back(&self) -> &T {
        if self.back_pos == 0 {
            self.chunks[self.back_chunk - 1][YQUEUE_GRANULARITY - 1]
                .as_ref()
                .unwrap()
        } else {
            self.chunks[self.back_chunk][self.back_pos - 1]
                .as_ref()
                .unwrap()
        }
    }

    pub fn push(&mut self, val: T) {
        self.chunks[self.back_chunk][self.back_pos] = Some(val);
        self.back_pos += 1;

        if self.back_pos == YQUEUE_GRANULARITY {
            let new_chunk = self.spare_chunk.take().unwrap_or_else(Self::alloc_chunk);
            self.chunks.push(new_chunk);
            self.back_chunk = self.chunks.len() - 1;
            self.back_pos = 0;
        }
    }

    pub fn pop(&mut self) -> T {
        let val = self.chunks[self.begin_chunk][self.begin_pos]
            .take()
            .unwrap();
        self.begin_pos += 1;

        if self.begin_pos == YQUEUE_GRANULARITY {
            let old_chunk = self.chunks[self.begin_chunk]
                .drain(..)
                .collect::<Vec<_>>();
            self.spare_chunk = Some(old_chunk);
            self.begin_chunk += 1;
            self.begin_pos = 0;
        }

        val
    }

    pub fn is_empty(&self) -> bool {
        self.begin_chunk == self.back_chunk && self.begin_pos == self.back_pos
    }
}

impl<T> Default for YQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_yqueue_basic() {
        let mut q = YQueue::new();
        assert!(q.is_empty());

        q.push(1);
        q.push(2);
        q.push(3);

        assert!(!q.is_empty());
        assert_eq!(*q.front(), 1);
        assert_eq!(*q.back(), 3);

        assert_eq!(q.pop(), 1);
        assert_eq!(q.pop(), 2);
        assert_eq!(q.pop(), 3);
        assert!(q.is_empty());
    }

    #[test]
    fn test_yqueue_many() {
        let mut q = YQueue::new();
        for i in 0..5000 {
            q.push(i);
        }
        for i in 0..5000 {
            assert_eq!(q.pop(), i);
        }
        assert!(q.is_empty());
    }
}
