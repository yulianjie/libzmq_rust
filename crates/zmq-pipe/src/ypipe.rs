use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub struct YPipeWriter<T> {
    inner: Arc<Mutex<YPipeInner<T>>>,
}

pub struct YPipeReader<T> {
    inner: Arc<Mutex<YPipeInner<T>>>,
}

struct YPipeInner<T> {
    queue: VecDeque<T>,
    writer_alive: bool,
    reader_alive: bool,
}

pub struct YPipe<T> {
    inner: Arc<Mutex<YPipeInner<T>>>,
}

impl<T> YPipe<T> {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(YPipeInner {
                queue: VecDeque::new(),
                writer_alive: true,
                reader_alive: true,
            })),
        }
    }

    pub fn split(self) -> (YPipeWriter<T>, YPipeReader<T>) {
        let inner = self.inner.clone();
        (
            YPipeWriter {
                inner: inner.clone(),
            },
            YPipeReader { inner },
        )
    }
}

impl<T> Default for YPipe<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> YPipeWriter<T> {
    pub fn write(&self, val: T, _incomplete: bool) {
        let mut inner = self.inner.lock().unwrap();
        inner.queue.push_back(val);
    }

    pub fn unwrite(&self) -> Option<T> {
        let mut inner = self.inner.lock().unwrap();
        inner.queue.pop_back()
    }

    pub fn flush(&self) -> bool {
        true
    }

    pub fn close(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.writer_alive = false;
    }
}

unsafe impl<T: Send> Send for YPipeWriter<T> {}

impl<T> YPipeReader<T> {
    pub fn check_read(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        !inner.queue.is_empty()
    }

    pub fn read(&self) -> Option<T> {
        let mut inner = self.inner.lock().unwrap();
        inner.queue.pop_front()
    }

    pub fn probe(&self) -> bool {
        self.check_read()
    }

    pub fn close(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.reader_alive = false;
    }
}

unsafe impl<T: Send> Send for YPipeReader<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ypipe_basic() {
        let pipe = YPipe::new();
        let (writer, reader) = pipe.split();

        writer.write(42u64, false);
        assert!(writer.flush());
        assert!(reader.check_read());
        assert_eq!(reader.read(), Some(42u64));
        assert!(!reader.check_read());
    }

    #[test]
    fn test_ypipe_multiple() {
        let pipe = YPipe::new();
        let (writer, reader) = pipe.split();

        writer.write(1u64, false);
        writer.write(2u64, false);
        writer.write(3u64, false);
        writer.flush();

        assert_eq!(reader.read(), Some(1u64));
        assert_eq!(reader.read(), Some(2u64));
        assert_eq!(reader.read(), Some(3u64));
        assert_eq!(reader.read(), None);
    }

    #[test]
    fn test_ypipe_unwrite() {
        let pipe = YPipe::new();
        let (writer, reader) = pipe.split();

        writer.write(1u64, false);
        writer.write(2u64, false);
        assert_eq!(writer.unwrite(), Some(2u64));
        writer.flush();

        assert_eq!(reader.read(), Some(1u64));
        assert_eq!(reader.read(), None);
    }

    #[test]
    fn test_ypipe_threaded() {
        let pipe = YPipe::new();
        let (writer, reader) = pipe.split();

        let handle = std::thread::spawn(move || {
            for i in 0..1000u64 {
                writer.write(i, false);
            }
            writer.flush();
        });

        let mut received = Vec::new();
        loop {
            if let Some(val) = reader.read() {
                received.push(val);
                if received.len() == 1000 {
                    break;
                }
            }
        }

        handle.join().unwrap();
        assert_eq!(received.len(), 1000);
        for (i, &val) in received.iter().enumerate() {
            assert_eq!(val, i as u64);
        }
    }
}
