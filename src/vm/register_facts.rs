//! Sorted sparse facts for the VM's bounded, byte-sized register keys.
//!
//! A contiguous allocation avoids a tree node for the many small states cloned
//! during fixed-point propagation. Values have the same clone/intersection semantics.

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RegisterFacts<V> {
    entries: Vec<(u8, V)>,
}

impl<V> Default for RegisterFacts<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> RegisterFacts<V> {
    pub(crate) const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub(crate) fn get(&self, register: &u8) -> Option<&V> {
        self.entries
            .binary_search_by_key(register, |&(key, _)| key)
            .ok()
            .map(|index| &self.entries[index].1)
    }

    pub(crate) fn insert(&mut self, register: u8, value: V) -> Option<V> {
        match self
            .entries
            .binary_search_by_key(&register, |&(key, _)| key)
        {
            Ok(index) => Some(std::mem::replace(&mut self.entries[index].1, value)),
            Err(index) => {
                self.entries.insert(index, (register, value));
                None
            }
        }
    }

    pub(crate) fn assign(&mut self, register: u8, value: Option<V>) {
        if let Some(value) = value {
            self.insert(register, value);
        } else if let Ok(index) = self
            .entries
            .binary_search_by_key(&register, |&(key, _)| key)
        {
            self.entries.remove(index);
        }
    }
}

impl<V: PartialEq> RegisterFacts<V> {
    pub(crate) fn intersect(&mut self, other: &Self) -> bool {
        let before = self.entries.len();
        if before == 0 {
            return false;
        }
        if other.entries.is_empty() {
            self.entries.clear();
            return true;
        }
        if before * 4 < other.entries.len() {
            // Sparse probes into a much larger state still favor binary search.
            self.entries
                .retain(|(register, value)| other.get(register) == Some(value));
        } else {
            // Both states are sorted: intersect in one forward merge rather than
            // searching the entire other state again for each register.
            let mut at = 0;
            self.entries.retain(|(register, value)| {
                while at < other.entries.len() && other.entries[at].0 < *register {
                    at += 1;
                }
                at < other.entries.len()
                    && other.entries[at].0 == *register
                    && other.entries[at].1 == *value
            });
        }
        self.entries.len() < before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn updates_and_clones_match_a_tree_for_every_register() {
        let mut facts = RegisterFacts::new();
        let mut tree = BTreeMap::new();
        let mut random = 17u32;
        for round in 0..1500 {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let register = (random >> 8) as u8;
            if round % 3 == 0 {
                facts.assign(register, None);
                tree.remove(&register);
            } else {
                assert_eq!(
                    facts.insert(register, random),
                    tree.insert(register, random)
                );
            }
            for key in 0..=u8::MAX {
                assert_eq!(facts.get(&key), tree.get(&key));
            }
            assert_eq!(
                facts.entries,
                tree.iter()
                    .map(|(&key, &value)| (key, value))
                    .collect::<Vec<_>>()
            );
        }
        let mut cloned = facts.clone();
        cloned.assign(0, Some(42));
        assert_eq!(facts.get(&0), tree.get(&0));
        assert_eq!(cloned.get(&0), Some(&42));
    }

    #[test]
    fn joins_forget_disagreements_and_nan_like_the_tree() {
        let mut left = RegisterFacts::new();
        left.insert(0, 1.0);
        left.insert(1, 2.0);
        left.insert(255, f64::NAN);
        let mut right = RegisterFacts::new();
        right.insert(0, 1.0);
        right.insert(1, 3.0);
        right.insert(255, f64::NAN);
        assert!(left.intersect(&right));
        assert_eq!(left.entries, vec![(0, 1.0)]);
        assert!(!left.intersect(&right));
        assert!(left.intersect(&RegisterFacts::new()));
        assert!(left.entries.is_empty());
    }

    #[test]
    fn balanced_and_sparse_joins_match_tree_intersection() {
        for left_size in [0, 1, 2, 4, 16, 64, 256] {
            for right_size in [0, 1, 2, 4, 16, 64, 256] {
                let mut left = RegisterFacts::new();
                let mut right = RegisterFacts::new();
                let mut a = BTreeMap::new();
                let mut b = BTreeMap::new();
                for i in 0..left_size {
                    let key = (i * 37 % 256) as u8;
                    left.insert(key, i);
                    a.insert(key, i);
                }
                for i in 0..right_size {
                    let key = (i * 53 % 256) as u8;
                    right.insert(key, i);
                    b.insert(key, i);
                }
                let before = a.len();
                a.retain(|k, v| b.get(k) == Some(v));
                assert_eq!(left.intersect(&right), a.len() != before);
                assert_eq!(left.entries, a.into_iter().collect::<Vec<_>>());
            }
        }
    }
}
