use std::sync::Arc;

const VSM_MAX_SIZE: usize = 33;

#[derive(Debug, Clone)]
enum Backing {
    Vsm {
        buf: [u8; VSM_MAX_SIZE],
        len: u8,
    },
    Heap(Arc<[u8]>),
    Const(&'static [u8]),
    Empty,
}

#[derive(Debug, Clone)]
pub struct Metadata {
    properties: Vec<(String, String)>,
}

impl Metadata {
    pub fn new() -> Self {
        Self {
            properties: Vec::new(),
        }
    }

    pub fn set(&mut self, key: &str, value: &str) {
        for prop in &mut self.properties {
            if prop.0 == key {
                prop.1 = value.to_string();
                return;
            }
        }
        self.properties.push((key.to_string(), value.to_string()));
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.properties.is_empty()
    }
}

impl Default for Metadata {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct Msg {
    backing: Backing,
    flags: u8,
    group: Option<String>,
    metadata: Option<Arc<Metadata>>,
}

pub const MSG_MORE: u8 = 1;
pub const MSG_SHARED: u8 = 128;
pub const MSG_COMMAND: u8 = 4;

impl Msg {
    pub fn new() -> Self {
        Self {
            backing: Backing::Empty,
            flags: 0,
            group: None,
            metadata: None,
        }
    }

    pub fn from_bytes(data: &[u8]) -> Self {
        if data.len() <= VSM_MAX_SIZE {
            let mut buf = [0u8; VSM_MAX_SIZE];
            buf[..data.len()].copy_from_slice(data);
            Self {
                backing: Backing::Vsm {
                    buf,
                    len: data.len() as u8,
                },
                flags: 0,
                group: None,
                metadata: None,
            }
        } else {
            Self {
                backing: Backing::Heap(Arc::from(data)),
                flags: 0,
                group: None,
                metadata: None,
            }
        }
    }

    pub fn from_static(data: &'static [u8]) -> Self {
        Self {
            backing: Backing::Const(data),
            flags: 0,
            group: None,
            metadata: None,
        }
    }

    pub fn init_size(size: usize) -> Self {
        if size <= VSM_MAX_SIZE {
            Self {
                backing: Backing::Vsm {
                    buf: [0u8; VSM_MAX_SIZE],
                    len: size as u8,
                },
                flags: 0,
                group: None,
                metadata: None,
            }
        } else {
            let data: Arc<[u8]> = vec![0u8; size].into();
            Self {
                backing: Backing::Heap(data),
                flags: 0,
                group: None,
                metadata: None,
            }
        }
    }

    pub fn init_delimiter() -> Self {
        Self {
            backing: Backing::Empty,
            flags: MSG_COMMAND,
            group: None,
            metadata: None,
        }
    }

    pub fn data(&self) -> &[u8] {
        match &self.backing {
            Backing::Vsm { buf, len } => &buf[..*len as usize],
            Backing::Heap(arc) => arc.as_ref(),
            Backing::Const(s) => s,
            Backing::Empty => &[],
        }
    }

    pub fn data_mut(&mut self) -> Option<&mut [u8]> {
        match &mut self.backing {
            Backing::Vsm { buf, len } => Some(&mut buf[..*len as usize]),
            Backing::Heap(arc) => {
                let arc_mut = Arc::make_mut(arc);
                Some(arc_mut)
            }
            Backing::Const(_) => None,
            Backing::Empty => None,
        }
    }

    pub fn size(&self) -> usize {
        match &self.backing {
            Backing::Vsm { len, .. } => *len as usize,
            Backing::Heap(arc) => arc.len(),
            Backing::Const(s) => s.len(),
            Backing::Empty => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.size() == 0
    }

    pub fn flags(&self) -> u8 {
        self.flags
    }

    pub fn set_flags(&mut self, flags: u8) {
        self.flags = flags;
    }

    pub fn is_more(&self) -> bool {
        self.flags & MSG_MORE != 0
    }

    pub fn set_more(&mut self, more: bool) {
        if more {
            self.flags |= MSG_MORE;
        } else {
            self.flags &= !MSG_MORE;
        }
    }

    pub fn is_shared(&self) -> bool {
        self.flags & MSG_SHARED != 0
    }

    pub fn is_delimiter(&self) -> bool {
        self.flags & MSG_COMMAND != 0 && matches!(self.backing, Backing::Empty)
    }

    pub fn is_vsm(&self) -> bool {
        matches!(self.backing, Backing::Vsm { .. })
    }

    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    pub fn set_group(&mut self, group: &str) {
        self.group = Some(group.to_string());
    }

    pub fn metadata(&self) -> Option<&Metadata> {
        self.metadata.as_deref()
    }

    pub fn set_metadata(&mut self, metadata: Metadata) {
        self.metadata = Some(Arc::new(metadata));
    }

    pub fn get_property(&self, key: &str) -> Option<&str> {
        self.metadata.as_ref().and_then(|m| m.get(key))
    }

    pub fn copy_to(&self, dest: &mut Msg) {
        dest.backing = self.backing.clone();
        dest.flags = self.flags;
        dest.group = self.group.clone();
        dest.metadata = self.metadata.clone();
    }

    pub fn move_to(&mut self, dest: &mut Msg) {
        std::mem::swap(self, dest);
        *self = Msg::new();
    }

    pub fn close(&mut self) {
        *self = Msg::new();
    }

    pub fn add_refs(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        match &self.backing {
            Backing::Heap(arc) => {
                for _ in 0..count {
                    let _ = arc.clone();
                }
                self.flags |= MSG_SHARED;
            }
            Backing::Const(_) => {
                self.flags |= MSG_SHARED;
            }
            _ => {}
        }
    }

    pub fn rm_refs(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        if let Backing::Heap(_) = &self.backing {
        }
    }
}

impl Default for Msg {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_msg_new() {
        let msg = Msg::new();
        assert_eq!(msg.size(), 0);
        assert!(msg.is_empty());
        assert!(!msg.is_more());
    }

    #[test]
    fn test_msg_vsm() {
        let data = b"hello";
        let msg = Msg::from_bytes(data);
        assert!(msg.is_vsm());
        assert_eq!(msg.data(), data);
        assert_eq!(msg.size(), 5);
    }

    #[test]
    fn test_msg_heap() {
        let data = vec![0xABu8; 100];
        let msg = Msg::from_bytes(&data);
        assert!(!msg.is_vsm());
        assert_eq!(msg.data(), &data[..]);
        assert_eq!(msg.size(), 100);
    }

    #[test]
    fn test_msg_init_size_vsm() {
        let msg = Msg::init_size(10);
        assert!(msg.is_vsm());
        assert_eq!(msg.size(), 10);
        assert!(msg.data().iter().all(|&b| b == 0));
    }

    #[test]
    fn test_msg_init_size_heap() {
        let msg = Msg::init_size(100);
        assert!(!msg.is_vsm());
        assert_eq!(msg.size(), 100);
    }

    #[test]
    fn test_msg_more_flag() {
        let mut msg = Msg::new();
        assert!(!msg.is_more());
        msg.set_more(true);
        assert!(msg.is_more());
        msg.set_more(false);
        assert!(!msg.is_more());
    }

    #[test]
    fn test_msg_copy() {
        let msg1 = Msg::from_bytes(b"test data");
        let mut msg2 = Msg::new();
        msg1.copy_to(&mut msg2);
        assert_eq!(msg1.data(), msg2.data());
        assert_eq!(msg1.size(), msg2.size());
    }

    #[test]
    fn test_msg_move() {
        let mut msg1 = Msg::from_bytes(b"test data");
        let mut msg2 = Msg::new();
        msg1.move_to(&mut msg2);
        assert_eq!(msg2.data(), b"test data");
        assert!(msg1.is_empty());
    }

    #[test]
    fn test_msg_delimiter() {
        let msg = Msg::init_delimiter();
        assert!(msg.is_delimiter());
        assert!(msg.is_empty());
    }

    #[test]
    fn test_msg_static() {
        let msg = Msg::from_static(b"static data");
        assert_eq!(msg.data(), b"static data");
    }

    #[test]
    fn test_msg_group() {
        let mut msg = Msg::new();
        assert!(msg.group().is_none());
        msg.set_group("test-group");
        assert_eq!(msg.group(), Some("test-group"));
    }

    #[test]
    fn test_msg_metadata() {
        let mut msg = Msg::new();
        assert!(msg.metadata().is_none());

        let mut meta = Metadata::new();
        meta.set("Socket-Type", "DEALER");
        msg.set_metadata(meta);

        assert_eq!(msg.get_property("Socket-Type"), Some("DEALER"));
        assert_eq!(msg.get_property("Nonexistent"), None);
    }

    #[test]
    fn test_msg_data_mut_vsm() {
        let mut msg = Msg::from_bytes(b"hello");
        let data = msg.data_mut().unwrap();
        data[0] = b'H';
        assert_eq!(msg.data(), b"Hello");
    }

    #[test]
    fn test_msg_close() {
        let mut msg = Msg::from_bytes(b"data");
        msg.close();
        assert!(msg.is_empty());
    }
}
