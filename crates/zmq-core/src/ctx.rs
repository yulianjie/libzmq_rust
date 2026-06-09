use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::config::*;
use crate::err::{ZmqError, ZmqResult};
use crate::io_thread::IoThread;
use crate::mailbox::Mailbox;

#[allow(dead_code)]
const SLOT_TERM: usize = 0;
#[allow(dead_code)]
const SLOT_REAPER: usize = 1;
const SLOT_IO_THREAD_BASE: usize = 2;

pub struct Context {
    io_threads: Vec<IoThread>,
    io_thread_count: AtomicI32,
    max_sockets: AtomicI32,
    max_msgsz: AtomicI32,
    #[allow(dead_code)]
    ipv6: AtomicBool,
    #[allow(dead_code)]
    blocky: AtomicBool,
    terminated: AtomicBool,
    slots: RwLock<Vec<Option<SlotEntry>>>,
    empty_slots: Mutex<Vec<usize>>,
    next_socket_id: Mutex<usize>,
    inproc_endpoints: RwLock<HashMap<String, InprocEndpoint>>,
    #[allow(dead_code)]
    thread_name_prefix: Mutex<String>,
}

struct SlotEntry {
    mailbox: Arc<Mailbox>,
    #[allow(dead_code)]
    slot_type: SlotType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotType {
    Term,
    Reaper,
    IoThread,
    Socket,
}

#[derive(Debug, Clone)]
pub struct InprocEndpoint {
    pub mailbox: Arc<Mailbox>,
    pub options: crate::options::Options,
}

impl Context {
    pub fn new(io_threads: i32) -> ZmqResult<Arc<Self>> {
        if io_threads < 0 {
            return Err(ZmqError::Einval);
        }

        let mut ctx = Self {
            io_threads: Vec::new(),
            io_thread_count: AtomicI32::new(io_threads),
            max_sockets: AtomicI32::new(ZMQ_MAX_SOCKETS_DFLT),
            max_msgsz: AtomicI32::new(ZMQ_MAX_MSGSZ_DFLT as i32),
            ipv6: AtomicBool::new(false),
            blocky: AtomicBool::new(true),
            terminated: AtomicBool::new(false),
            slots: RwLock::new(Vec::new()),
            empty_slots: Mutex::new(Vec::new()),
            next_socket_id: Mutex::new(SLOT_IO_THREAD_BASE + io_threads as usize),
            inproc_endpoints: RwLock::new(HashMap::new()),
            thread_name_prefix: Mutex::new(String::new()),
        };

        {
            let mut slots = ctx.slots.write().unwrap();

            slots.push(Some(SlotEntry {
                mailbox: Arc::new(Mailbox::new()),
                slot_type: SlotType::Term,
            }));

            slots.push(Some(SlotEntry {
                mailbox: Arc::new(Mailbox::new()),
                slot_type: SlotType::Reaper,
            }));

            for i in 0..io_threads as usize {
                let io_thread = IoThread::new(i);
                slots.push(Some(SlotEntry {
                    mailbox: io_thread.mailbox().clone(),
                    slot_type: SlotType::IoThread,
                }));
                ctx.io_threads.push(io_thread);
            }
        }

        Ok(Arc::new(ctx))
    }

    pub fn set(&self, option: i32, value: i32) -> ZmqResult<()> {
        match option {
            ZMQ_IO_THREADS => {
                if value < 0 {
                    return Err(ZmqError::Einval);
                }
                self.io_thread_count.store(value, Ordering::Release);
                Ok(())
            }
            ZMQ_MAX_SOCKETS => {
                if value < 1 {
                    return Err(ZmqError::Einval);
                }
                self.max_sockets.store(value, Ordering::Release);
                Ok(())
            }
            ZMQ_MAX_MSGSZ => {
                if value < 0 {
                    return Err(ZmqError::Einval);
                }
                self.max_msgsz.store(value, Ordering::Release);
                Ok(())
            }
            ZMQ_THREAD_NAME_PREFIX => Ok(()),
            _ => Err(ZmqError::Einval),
        }
    }

    pub fn get(&self, option: i32) -> ZmqResult<i32> {
        match option {
            ZMQ_IO_THREADS => Ok(self.io_thread_count.load(Ordering::Acquire)),
            ZMQ_MAX_SOCKETS => Ok(self.max_sockets.load(Ordering::Acquire)),
            ZMQ_SOCKET_LIMIT => Ok(65535),
            ZMQ_MAX_MSGSZ => Ok(self.max_msgsz.load(Ordering::Acquire)),
            ZMQ_MSG_T_SIZE => Ok(64),
            _ => Err(ZmqError::Einval),
        }
    }

    pub fn allocate_socket_id(&self) -> ZmqResult<usize> {
        let mut empty = self.empty_slots.lock().unwrap();
        if let Some(slot) = empty.pop() {
            return Ok(slot);
        }

        let mut next_id = self.next_socket_id.lock().unwrap();
        let id = *next_id;
        *next_id += 1;

        let mut slots = self.slots.write().unwrap();
        while slots.len() <= id {
            slots.push(None);
        }

        Ok(id)
    }

    pub fn register_socket(&self, socket_id: usize, mailbox: Arc<Mailbox>) -> ZmqResult<()> {
        let mut slots = self.slots.write().unwrap();
        while slots.len() <= socket_id {
            slots.push(None);
        }
        slots[socket_id] = Some(SlotEntry {
            mailbox,
            slot_type: SlotType::Socket,
        });
        Ok(())
    }

    pub fn unregister_socket(&self, socket_id: usize) {
        let mut slots = self.slots.write().unwrap();
        if socket_id < slots.len() {
            slots[socket_id] = None;
        }
        let mut empty = self.empty_slots.lock().unwrap();
        empty.push(socket_id);
    }

    pub fn choose_io_thread(&self, affinity: u64) -> Option<Arc<Mailbox>> {
        let slots = self.slots.read().unwrap();
        let io_count = self.io_thread_count.load(Ordering::Acquire) as usize;

        if io_count == 0 {
            return None;
        }

        if affinity != 0 {
            for i in 0..io_count {
                if affinity & (1u64 << i) != 0 {
                    let slot_idx = SLOT_IO_THREAD_BASE + i;
                    if slot_idx < slots.len() {
                        if let Some(entry) = &slots[slot_idx] {
                            return Some(entry.mailbox.clone());
                        }
                    }
                }
            }
        }

        let slot_idx = SLOT_IO_THREAD_BASE;
        if slot_idx < slots.len() {
            if let Some(entry) = &slots[slot_idx] {
                return Some(entry.mailbox.clone());
            }
        }

        None
    }

    pub fn register_inproc_endpoint(&self, name: &str, endpoint: InprocEndpoint) {
        let mut endpoints = self.inproc_endpoints.write().unwrap();
        endpoints.insert(name.to_string(), endpoint);
    }

    pub fn unregister_inproc_endpoint(&self, name: &str) {
        let mut endpoints = self.inproc_endpoints.write().unwrap();
        endpoints.remove(name);
    }

    pub fn find_inproc_endpoint(&self, name: &str) -> Option<InprocEndpoint> {
        let endpoints = self.inproc_endpoints.read().unwrap();
        endpoints.get(name).cloned()
    }

    pub fn terminate(&self) {
        if self.terminated.swap(true, Ordering::AcqRel) {
            return;
        }

        for io_thread in &self.io_threads {
            let _ = io_thread.send_command(crate::command::Command::Stop);
        }
    }

    pub fn is_terminated(&self) -> bool {
        self.terminated.load(Ordering::Acquire)
    }

    pub fn has(&self, capability: &str) -> bool {
        matches!(
            capability,
            "ipc" | "inproc" | "tcp" | "udp" | "curve" | "plain" | "null"
        )
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ctx_creation() {
        let ctx = Context::new(1).unwrap();
        assert!(!ctx.is_terminated());
    }

    #[test]
    fn test_ctx_set_get() {
        let ctx = Context::new(1).unwrap();
        assert_eq!(ctx.get(ZMQ_IO_THREADS).unwrap(), 1);
        assert_eq!(ctx.get(ZMQ_MAX_SOCKETS).unwrap(), ZMQ_MAX_SOCKETS_DFLT);

        ctx.set(ZMQ_MAX_SOCKETS, 2048).unwrap();
        assert_eq!(ctx.get(ZMQ_MAX_SOCKETS).unwrap(), 2048);
    }

    #[test]
    fn test_ctx_invalid_io_threads() {
        let ctx = Context::new(1).unwrap();
        assert!(ctx.set(ZMQ_IO_THREADS, -1).is_err());
    }

    #[test]
    fn test_ctx_socket_limit() {
        let ctx = Context::new(1).unwrap();
        assert_eq!(ctx.get(ZMQ_SOCKET_LIMIT).unwrap(), 65535);
    }

    #[test]
    fn test_ctx_terminate() {
        let ctx = Context::new(1).unwrap();
        assert!(!ctx.is_terminated());
        ctx.terminate();
        assert!(ctx.is_terminated());
    }

    #[test]
    fn test_ctx_allocate_socket_id() {
        let ctx = Context::new(1).unwrap();
        let id1 = ctx.allocate_socket_id().unwrap();
        let id2 = ctx.allocate_socket_id().unwrap();
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_ctx_register_unregister_socket() {
        let ctx = Context::new(1).unwrap();
        let id = ctx.allocate_socket_id().unwrap();
        let mailbox = Arc::new(Mailbox::new());
        ctx.register_socket(id, mailbox).unwrap();
        ctx.unregister_socket(id);
    }

    #[test]
    fn test_ctx_inproc_endpoints() {
        let ctx = Context::new(1).unwrap();
        let mailbox = Arc::new(Mailbox::new());
        let endpoint = InprocEndpoint {
            mailbox,
            options: crate::options::Options::default(),
        };
        ctx.register_inproc_endpoint("test", endpoint);
        assert!(ctx.find_inproc_endpoint("test").is_some());
        assert!(ctx.find_inproc_endpoint("nonexistent").is_none());
        ctx.unregister_inproc_endpoint("test");
        assert!(ctx.find_inproc_endpoint("test").is_none());
    }

    #[test]
    fn test_ctx_has_capability() {
        let ctx = Context::new(1).unwrap();
        assert!(ctx.has("tcp"));
        assert!(ctx.has("inproc"));
        assert!(ctx.has("ipc"));
        assert!(ctx.has("curve"));
        assert!(!ctx.has("pgm"));
        assert!(!ctx.has("tipc"));
    }

    #[test]
    fn test_ctx_choose_io_thread() {
        let ctx = Context::new(2).unwrap();
        let mailbox = ctx.choose_io_thread(0);
        assert!(mailbox.is_some());

        let mailbox = ctx.choose_io_thread(1);
        assert!(mailbox.is_some());
    }

    #[test]
    fn test_ctx_zero_io_threads() {
        let ctx = Context::new(0).unwrap();
        let mailbox = ctx.choose_io_thread(0);
        assert!(mailbox.is_none());
    }

    #[test]
    fn test_ctx_multiple_io_threads() {
        let ctx = Context::new(4).unwrap();
        for _ in 0..10 {
            let mailbox = ctx.choose_io_thread(0);
            assert!(mailbox.is_some());
        }
    }
}
