use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use crate::err::{ZmqError, ZmqResult};
use crate::mailbox::Mailbox;
use crate::options::Options;

#[derive(Debug, Clone)]
pub struct InprocEndpoint {
    pub name: String,
    pub mailbox: Arc<Mailbox>,
    pub options: Options,
}

pub struct InprocRegistry {
    endpoints: Mutex<HashMap<String, InprocEndpoint>>,
}

impl InprocRegistry {
    pub fn new() -> Self {
        Self {
            endpoints: Mutex::new(HashMap::new()),
        }
    }

    pub fn register(&self, name: &str, mailbox: Arc<Mailbox>, options: Options) -> ZmqResult<()> {
        let mut endpoints = self.endpoints.lock().unwrap();
        
        if endpoints.contains_key(name) {
            return Err(ZmqError::Eaddrinuse);
        }

        endpoints.insert(name.to_string(), InprocEndpoint {
            name: name.to_string(),
            mailbox,
            options,
        });

        Ok(())
    }

    pub fn unregister(&self, name: &str) -> ZmqResult<()> {
        let mut endpoints = self.endpoints.lock().unwrap();
        
        if endpoints.remove(name).is_none() {
            return Err(ZmqError::Enodev);
        }

        Ok(())
    }

    pub fn find(&self, name: &str) -> Option<InprocEndpoint> {
        let endpoints = self.endpoints.lock().unwrap();
        endpoints.get(name).cloned()
    }

    pub fn connect(&self, name: &str) -> ZmqResult<InprocEndpoint> {
        let endpoints = self.endpoints.lock().unwrap();
        
        endpoints.get(name).cloned().ok_or(ZmqError::Econnrefused)
    }
}

impl Default for InprocRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_register() {
        let registry = InprocRegistry::new();
        let mailbox = Arc::new(Mailbox::new());
        let result = registry.register("test", mailbox, Options::default());
        assert!(result.is_ok());
    }

    #[test]
    fn test_registry_register_duplicate() {
        let registry = InprocRegistry::new();
        let mailbox1 = Arc::new(Mailbox::new());
        let mailbox2 = Arc::new(Mailbox::new());
        
        registry.register("test", mailbox1, Options::default()).unwrap();
        let result = registry.register("test", mailbox2, Options::default());
        assert!(result.is_err());
    }

    #[test]
    fn test_registry_unregister() {
        let registry = InprocRegistry::new();
        let mailbox = Arc::new(Mailbox::new());
        registry.register("test", mailbox, Options::default()).unwrap();
        
        let result = registry.unregister("test");
        assert!(result.is_ok());
    }

    #[test]
    fn test_registry_unregister_nonexistent() {
        let registry = InprocRegistry::new();
        let result = registry.unregister("test");
        assert!(result.is_err());
    }

    #[test]
    fn test_registry_find() {
        let registry = InprocRegistry::new();
        let mailbox = Arc::new(Mailbox::new());
        registry.register("test", mailbox, Options::default()).unwrap();
        
        let endpoint = registry.find("test");
        assert!(endpoint.is_some());
        assert_eq!(endpoint.unwrap().name, "test");
    }

    #[test]
    fn test_registry_connect() {
        let registry = InprocRegistry::new();
        let mailbox = Arc::new(Mailbox::new());
        registry.register("test", mailbox, Options::default()).unwrap();
        
        let endpoint = registry.connect("test");
        assert!(endpoint.is_ok());
    }

    #[test]
    fn test_registry_connect_nonexistent() {
        let registry = InprocRegistry::new();
        let result = registry.connect("test");
        assert!(result.is_err());
    }
}
