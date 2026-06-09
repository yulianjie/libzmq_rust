#[derive(Debug)]
enum TrieNode {
    Empty,
    Leaf {
        prefix: Vec<u8>,
        refcount: u32,
    },
    Branch {
        prefix: Vec<u8>,
        children: Vec<(u8, Box<TrieNode>)>,
        refcount: u32,
    },
}

pub struct Trie {
    root: TrieNode,
}

impl Trie {
    pub fn new() -> Self {
        Self {
            root: TrieNode::Empty,
        }
    }

    pub fn add(&mut self, prefix: &[u8]) -> bool {
        let root = std::mem::replace(&mut self.root, TrieNode::Empty);
        let (new_root, added) = Self::add_to_node(root, prefix);
        self.root = new_root;
        added
    }

    fn add_to_node(node: TrieNode, prefix: &[u8]) -> (TrieNode, bool) {
        match node {
            TrieNode::Empty => (
                TrieNode::Leaf {
                    prefix: prefix.to_vec(),
                    refcount: 1,
                },
                true,
            ),
            TrieNode::Leaf {
                prefix: existing,
                refcount,
            } => {
                if existing == prefix {
                    (
                        TrieNode::Leaf {
                            prefix: existing,
                            refcount: refcount + 1,
                        },
                        false,
                    )
                } else {
                    let common_len = common_prefix_len(&existing, prefix);
                    let mut children = Vec::new();

                    if common_len < existing.len() {
                        let child_key = existing[common_len];
                        let child_prefix = existing[common_len + 1..].to_vec();
                        children.push((
                            child_key,
                            Box::new(TrieNode::Leaf {
                                prefix: child_prefix,
                                refcount: 1,
                            }),
                        ));
                    }

                    if common_len < prefix.len() {
                        let child_key = prefix[common_len];
                        let child_prefix = prefix[common_len + 1..].to_vec();
                        children.push((
                            child_key,
                            Box::new(TrieNode::Leaf {
                                prefix: child_prefix,
                                refcount: 1,
                            }),
                        ));
                    }

                    let new_prefix = existing[..common_len].to_vec();
                    (
                        TrieNode::Branch {
                            prefix: new_prefix,
                            children,
                            refcount: if common_len == prefix.len() { 1 } else { 0 },
                        },
                        true,
                    )
                }
            }
            TrieNode::Branch {
                prefix: existing,
                mut children,
                refcount,
            } => {
                let common_len = common_prefix_len(&existing, prefix);

                if common_len < existing.len() {
                    let branch_key = existing[common_len];
                    let branch_rest = existing[common_len + 1..].to_vec();

                    let new_branch = TrieNode::Branch {
                        prefix: branch_rest,
                        children,
                        refcount,
                    };

                    let mut branch_children = Vec::new();
                    branch_children.push((branch_key, Box::new(new_branch)));

                    if common_len < prefix.len() {
                        let child_key = prefix[common_len];
                        let child_prefix = prefix[common_len + 1..].to_vec();
                        branch_children.push((
                            child_key,
                            Box::new(TrieNode::Leaf {
                                prefix: child_prefix,
                                refcount: 1,
                            }),
                        ));
                    }

                    (
                        TrieNode::Branch {
                            prefix: existing[..common_len].to_vec(),
                            children: branch_children,
                            refcount: if common_len == prefix.len() { 1 } else { 0 },
                        },
                        true,
                    )
                } else {
                    let remaining = &prefix[common_len..];
                    if remaining.is_empty() {
                        (
                            TrieNode::Branch {
                                prefix: existing,
                                children,
                                refcount: refcount + 1,
                            },
                            false,
                        )
                    } else {
                        let child_key = remaining[0];
                        let child_prefix = &remaining[1..];

                        let mut _found = false;
                        for (key, child) in children.iter_mut() {
                            if *key == child_key {
                                let old_child = std::mem::replace(child.as_mut(), TrieNode::Empty);
                                let (new_child, added) =
                                    Self::add_to_node(old_child, child_prefix);
                                **child = new_child;
                                _found = true;
                                return (
                                    TrieNode::Branch {
                                        prefix: existing,
                                        children,
                                        refcount,
                                    },
                                    added,
                                );
                            }
                        }

                        if !_found {
                            children.push((
                                child_key,
                                Box::new(TrieNode::Leaf {
                                    prefix: child_prefix.to_vec(),
                                    refcount: 1,
                                }),
                            ));
                        }

                        (
                            TrieNode::Branch {
                                prefix: existing,
                                children,
                                refcount,
                            },
                            true,
                        )
                    }
                }
            }
        }
    }

    pub fn remove(&mut self, prefix: &[u8]) -> bool {
        let root = std::mem::replace(&mut self.root, TrieNode::Empty);
        let (new_root, removed) = Self::remove_from_node(root, prefix);
        self.root = new_root;
        removed
    }

    fn remove_from_node(node: TrieNode, prefix: &[u8]) -> (TrieNode, bool) {
        match node {
            TrieNode::Empty => (TrieNode::Empty, false),
            TrieNode::Leaf {
                prefix: existing,
                refcount,
            } => {
                if existing == prefix {
                    if refcount > 1 {
                        (
                            TrieNode::Leaf {
                                prefix: existing,
                                refcount: refcount - 1,
                            },
                            true,
                        )
                    } else {
                        (TrieNode::Empty, true)
                    }
                } else {
                    (
                        TrieNode::Leaf {
                            prefix: existing,
                            refcount,
                        },
                        false,
                    )
                }
            }
            TrieNode::Branch {
                prefix: existing,
                mut children,
                refcount,
            } => {
                let common_len = common_prefix_len(&existing, prefix);
                if common_len < existing.len() {
                    return (
                        TrieNode::Branch {
                            prefix: existing,
                            children,
                            refcount,
                        },
                        false,
                    );
                }

                let remaining = &prefix[common_len..];
                if remaining.is_empty() {
                    if refcount > 0 {
                        (
                            TrieNode::Branch {
                                prefix: existing,
                                children,
                                refcount: refcount - 1,
                            },
                            true,
                        )
                    } else {
                        (
                            TrieNode::Branch {
                                prefix: existing,
                                children,
                                refcount,
                            },
                            false,
                        )
                    }
                } else {
                    let child_key = remaining[0];
                    let child_prefix = &remaining[1..];

                    for (key, child) in children.iter_mut() {
                        if *key == child_key {
                            let old_child = std::mem::replace(child.as_mut(), TrieNode::Empty);
                            let (new_child, removed) =
                                Self::remove_from_node(old_child, child_prefix);
                            **child = new_child;
                            return (
                                TrieNode::Branch {
                                    prefix: existing,
                                    children,
                                    refcount,
                                },
                                removed,
                            );
                        }
                    }

                    (
                        TrieNode::Branch {
                            prefix: existing,
                            children,
                            refcount,
                        },
                        false,
                    )
                }
            }
        }
    }

    pub fn check(&self, data: &[u8]) -> bool {
        Self::check_node(&self.root, data)
    }

    fn check_node(node: &TrieNode, data: &[u8]) -> bool {
        match node {
            TrieNode::Empty => false,
            TrieNode::Leaf {
                prefix, refcount, ..
            } => {
                if *refcount == 0 {
                    return false;
                }
                data.starts_with(prefix)
            }
            TrieNode::Branch {
                prefix,
                children,
                refcount,
            } => {
                if !data.starts_with(prefix) {
                    return false;
                }

                if *refcount > 0 {
                    return true;
                }

                let remaining = &data[prefix.len()..];
                if remaining.is_empty() {
                    return false;
                }

                let child_key = remaining[0];
                let child_data = &remaining[1..];

                for (key, child) in children {
                    if *key == child_key {
                        return Self::check_node(child, child_data);
                    }
                }

                false
            }
        }
    }
}

impl Default for Trie {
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
    fn test_trie_empty() {
        let trie = Trie::new();
        assert!(!trie.check(b"hello"));
    }

    #[test]
    fn test_trie_add_and_check() {
        let mut trie = Trie::new();
        assert!(trie.add(b"hello"));
        assert!(trie.check(b"hello world"));
        assert!(trie.check(b"hello"));
        assert!(!trie.check(b"hell"));
    }

    #[test]
    fn test_trie_remove() {
        let mut trie = Trie::new();
        trie.add(b"hello");
        assert!(trie.check(b"hello world"));
        assert!(trie.remove(b"hello"));
        assert!(!trie.check(b"hello world"));
    }

    #[test]
    fn test_trie_multiple_prefixes() {
        let mut trie = Trie::new();
        trie.add(b"hello");
        trie.add(b"help");
        assert!(trie.check(b"hello world"));
        assert!(trie.check(b"help me"));
        assert!(!trie.check(b"hex"));
    }

    #[test]
    fn test_trie_refcount() {
        let mut trie = Trie::new();
        assert!(trie.add(b"hello"));
        assert!(!trie.add(b"hello"));
        assert!(trie.remove(b"hello"));
        assert!(trie.check(b"hello"));
        assert!(trie.remove(b"hello"));
        assert!(!trie.check(b"hello"));
    }

    #[test]
    fn test_trie_empty_prefix() {
        let mut trie = Trie::new();
        trie.add(b"");
        assert!(trie.check(b"anything"));
        assert!(trie.check(b""));
    }
}
