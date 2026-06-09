use std::sync::Mutex;

pub struct DBuffer<T> {
    slot: Mutex<Option<T>>,
}

impl<T> DBuffer<T> {
    pub fn new() -> Self {
        Self {
            slot: Mutex::new(None),
        }
    }

    pub fn write(&self, val: T) {
        let mut slot = self.slot.lock().unwrap();
        *slot = Some(val);
    }

    pub fn read(&self) -> Option<T> {
        let mut slot = self.slot.lock().unwrap();
        slot.take()
    }

    pub fn check_read(&self) -> bool {
        let slot = self.slot.lock().unwrap();
        slot.is_some()
    }

    pub fn try_write(&self, val: T) -> Result<(), T> {
        match self.slot.try_lock() {
            Ok(mut slot) => {
                *slot = Some(val);
                Ok(())
            }
            Err(_) => Err(val),
        }
    }
}

impl<T> Default for DBuffer<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dbuffer_basic() {
        let db = DBuffer::new();
        assert!(!db.check_read());

        db.write(42);
        assert!(db.check_read());
        assert_eq!(db.read(), Some(42));
        assert!(!db.check_read());
    }

    #[test]
    fn test_dbuffer_overwrite() {
        let db = DBuffer::new();
        db.write(1);
        db.write(2);
        assert_eq!(db.read(), Some(2));
    }
}
