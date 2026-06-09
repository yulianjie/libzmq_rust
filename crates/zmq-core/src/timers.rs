use std::collections::BTreeMap;
use std::time::Duration;

pub struct Timers {
    timers: BTreeMap<u64, Vec<TimerEntry>>,
    next_id: u64,
    cancelled: std::collections::HashSet<u64>,
    now_fn: Box<dyn Fn() -> u64 + Send>,
}

struct TimerEntry {
    id: u64,
    interval: Duration,
    recurring: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerId(pub u64);

impl Timers {
    pub fn new() -> Self {
        Self {
            timers: BTreeMap::new(),
            next_id: 1,
            cancelled: std::collections::HashSet::new(),
            now_fn: Box::new(crate::clock::Clock::now_ms),
        }
    }

    pub fn add(&mut self, interval: Duration, recurring: bool) -> TimerId {
        let id = self.next_id;
        self.next_id += 1;

        let now = (self.now_fn)();
        let expiry = now + interval.as_millis() as u64;

        self.timers
            .entry(expiry)
            .or_default()
            .push(TimerEntry {
                id,
                interval,
                recurring,
            });

        TimerId(id)
    }

    pub fn cancel(&mut self, id: TimerId) {
        self.cancelled.insert(id.0);
    }

    pub fn timeout(&self) -> Option<Duration> {
        if let Some((&expiry, _)) = self.timers.iter().next() {
            let now = (self.now_fn)();
            if expiry <= now {
                Some(Duration::ZERO)
            } else {
                Some(Duration::from_millis(expiry - now))
            }
        } else {
            None
        }
    }

    pub fn execute<F>(&mut self, mut callback: F)
    where
        F: FnMut(TimerId),
    {
        let now = (self.now_fn)();
        let mut expired_keys = Vec::new();

        for (&expiry, _) in self.timers.iter() {
            if expiry > now {
                break;
            }
            expired_keys.push(expiry);
        }

        for key in expired_keys {
            if let Some(entries) = self.timers.remove(&key) {
                for entry in entries {
                    if self.cancelled.remove(&entry.id) {
                        continue;
                    }
                    callback(TimerId(entry.id));
                    if entry.recurring {
                        let new_expiry = now + entry.interval.as_millis() as u64;
                        self.timers
                            .entry(new_expiry)
                            .or_default()
                            .push(TimerEntry {
                                id: entry.id,
                                interval: entry.interval,
                                recurring: true,
                            });
                    }
                }
            }
        }
    }
}

impl Default for Timers {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timers_add_and_timeout() {
        let mut timers = Timers::new();
        let id = timers.add(Duration::from_millis(100), false);
        assert_eq!(id.0, 1);
        assert!(timers.timeout().is_some());
    }

    #[test]
    fn test_timers_cancel() {
        let mut timers = Timers::new();
        let id = timers.add(Duration::from_millis(100), false);
        timers.cancel(id);
        let mut fired = Vec::new();
        std::thread::sleep(Duration::from_millis(150));
        timers.execute(|tid| fired.push(tid));
        assert!(fired.is_empty());
    }

    #[test]
    fn test_timers_execute() {
        let mut timers = Timers::new();
        timers.add(Duration::from_millis(10), false);
        std::thread::sleep(Duration::from_millis(50));
        let mut fired = Vec::new();
        timers.execute(|tid| fired.push(tid));
        assert_eq!(fired.len(), 1);
    }

    #[test]
    fn test_timers_recurring() {
        let mut timers = Timers::new();
        timers.add(Duration::from_millis(10), true);
        std::thread::sleep(Duration::from_millis(50));
        let mut fired = Vec::new();
        timers.execute(|tid| fired.push(tid));
        assert_eq!(fired.len(), 1);
        assert!(timers.timeout().is_some());
    }

    #[test]
    fn test_timers_empty_timeout() {
        let timers = Timers::new();
        assert!(timers.timeout().is_none());
    }
}
