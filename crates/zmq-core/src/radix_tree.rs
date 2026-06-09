#[derive(Debug)]
struct RadixNode {
    prefix: Vec<u8>,
    refcount: u32,
    children: Vec<(u8, Box<RadixNode>)>,
}

impl RadixNode {
    fn new(prefix: Vec<u8>) -> Self {
        Self {
            prefix,
            refcount: 0,
            children: Vec::new(),
        }
    }
}

pub struct RadixTree {
    root: RadixNode,
}

impl RadixTree {
    pub fn new() -> Self {
        Self {
            root: RadixNode::new(Vec::new()),
        }
    }

    pub fn add(&mut self, key: &[u8]) -> bool {
        let root = std::mem::replace(&mut self.root, RadixNode::new(Vec::new()));
        let (new_root, added) = Self::add_to_node(root, key);
        self.root = new_root;
        added
    }

    fn add_to_node(mut node: RadixNode, key: &[u8]) -> (RadixNode, bool) {
        let common_len = common_prefix_len(&node.prefix, key);

        if common_len < node.prefix.len() {
            let old_suffix = node.prefix[common_len + 1..].to_vec();
            let old_key = node.prefix[common_len];
            let old_children = std::mem::take(&mut node.children);
            let old_refcount = node.refcount;

            node.prefix = node.prefix[..common_len].to_vec();
            node.refcount = 0;

            let old_node = RadixNode {
                prefix: old_suffix,
                refcount: old_refcount,
                children: old_children,
            };

            if key.len() > common_len {
                let new_key = key[common_len];
                let new_suffix = key[common_len + 1..].to_vec();

                if old_key == new_key {
                    let (updated_old, added) = Self::add_to_node(old_node, &new_suffix);
                    node.children.push((old_key, Box::new(updated_old)));
                    return (node, added);
                }

                node.children.push((old_key, Box::new(old_node)));
                let mut new_child = RadixNode::new(new_suffix);
                new_child.refcount = 1;
                node.children.push((new_key, Box::new(new_child)));
                return (node, true);
            }

            node.children.push((old_key, Box::new(old_node)));
            node.refcount = 1;
            return (node, true);
        }

        let remaining = &key[common_len..];

        if remaining.is_empty() {
            let was_zero = node.refcount == 0;
            node.refcount += 1;
            return (node, was_zero);
        }

        let child_key = remaining[0];
        let child_suffix = &remaining[1..];

        for (key, child) in node.children.iter_mut() {
            if *key == child_key {
                let old_child = std::mem::replace(child.as_mut(), RadixNode::new(Vec::new()));
                let (new_child, added) = Self::add_to_node(old_child, child_suffix);
                **child = new_child;
                return (node, added);
            }
        }

        let mut new_child = RadixNode::new(child_suffix.to_vec());
        new_child.refcount = 1;
        node.children.push((child_key, Box::new(new_child)));
        (node, true)
    }

    pub fn remove(&mut self, key: &[u8]) -> bool {
        let root = std::mem::replace(&mut self.root, RadixNode::new(Vec::new()));
        let (new_root, removed) = Self::remove_from_node(root, key);
        self.root = new_root;
        removed
    }

    fn remove_from_node(mut node: RadixNode, key: &[u8]) -> (RadixNode, bool) {
        let common_len = common_prefix_len(&node.prefix, key);

        if common_len < node.prefix.len() {
            return (node, false);
        }

        let remaining = &key[common_len..];

        if remaining.is_empty() {
            if node.refcount > 0 {
                node.refcount -= 1;
                return (node, true);
            }
            return (node, false);
        }

        let child_key = remaining[0];
        let child_suffix = &remaining[1..];

        for (key, child) in node.children.iter_mut() {
            if *key == child_key {
                let old_child = std::mem::replace(child.as_mut(), RadixNode::new(Vec::new()));
                let (new_child, removed) = Self::remove_from_node(old_child, child_suffix);
                **child = new_child;
                return (node, removed);
            }
        }

        (node, false)
    }

    pub fn check(&self, key: &[u8]) -> bool {
        Self::check_node(&self.root, key)
    }

    fn check_node(node: &RadixNode, key: &[u8]) -> bool {
        let common_len = common_prefix_len(&node.prefix, key);

        if common_len < node.prefix.len() {
            return false;
        }

        if node.refcount > 0 {
            return true;
        }

        let remaining = &key[common_len..];
        if remaining.is_empty() {
            return false;
        }

        let child_key = remaining[0];
        let child_suffix = &remaining[1..];

        for (key, child) in &node.children {
            if *key == child_key {
                return Self::check_node(child, child_suffix);
            }
        }

        false
    }
}

impl Default for RadixTree {
    fn default() -> Self {
        Self::new()
    }
}

fn common_prefix_len(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_radix_empty() {
        let tree = RadixTree::new();
        assert!(!tree.check(b"hello"));
    }

    #[test]
    fn test_radix_add_and_check() {
        let mut tree = RadixTree::new();
        assert!(tree.add(b"hello"));
        assert!(tree.check(b"hello world"));
        assert!(tree.check(b"hello"));
    }

    #[test]
    fn test_radix_remove() {
        let mut tree = RadixTree::new();
        tree.add(b"hello");
        assert!(tree.remove(b"hello"));
        assert!(!tree.check(b"hello"));
    }

    #[test]
    fn test_radix_multiple_keys() {
        let mut tree = RadixTree::new();
        tree.add(b"hello");
        tree.add(b"help");
        assert!(tree.check(b"hello world"));
        assert!(tree.check(b"help me"));
    }

    #[test]
    fn test_radix_refcount() {
        let mut tree = RadixTree::new();
        assert!(tree.add(b"hello"));
        assert!(!tree.add(b"hello"));
        assert!(tree.remove(b"hello"));
        assert!(tree.check(b"hello"));
        assert!(tree.remove(b"hello"));
        assert!(!tree.check(b"hello"));
    }
}
