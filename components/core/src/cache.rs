//! Bounded weighted LRU for immutable decoded read models; no network I/O under its mutex.
use std::{
    collections::{BTreeMap, HashMap},
    hash::Hash,
    sync::Arc,
};

struct Entry<V> {
    value: Arc<V>,
    weight: usize,
    used: u64,
}
/// Entries by key plus a use-ordered index, so eviction and use stay logarithmic at thousands of entries.
pub struct Cache<K, V> {
    entries: HashMap<K, Entry<V>>,
    order: BTreeMap<u64, K>,
    capacity: usize,
    budget: usize,
    weight: usize,
    clock: u64,
}
impl<K: Eq + Hash + Clone, V> Cache<K, V> {
    pub fn new(capacity: usize, budget: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: BTreeMap::new(),
            capacity,
            budget,
            weight: 0,
            clock: 0,
        }
    }
    fn tick(&mut self) -> u64 {
        self.clock = self.clock.saturating_add(1);
        self.clock
    }
    pub fn get(&mut self, key: &K) -> Option<Arc<V>> {
        let now = self.tick();
        let entry = self.entries.get_mut(key)?;
        self.order.remove(&entry.used);
        entry.used = now;
        self.order.insert(now, key.clone());
        Some(entry.value.clone())
    }
    pub fn insert(&mut self, key: K, value: Arc<V>, weight: usize) {
        self.remove(&key);
        if weight > self.budget || self.capacity == 0 {
            return;
        }
        while self.entries.len() >= self.capacity || self.weight + weight > self.budget {
            let Some((_, oldest)) = self.order.pop_first() else {
                break;
            };
            if let Some(old) = self.entries.remove(&oldest) {
                self.weight -= old.weight;
            }
        }
        let used = self.tick();
        self.weight += weight;
        self.order.insert(used, key.clone());
        self.entries.insert(
            key,
            Entry {
                value,
                weight,
                used,
            },
        );
    }
    /// Drops one entry; snapshots already handed out stay valid.
    pub fn remove(&mut self, key: &K) {
        if let Some(old) = self.entries.remove(key) {
            self.order.remove(&old.used);
            self.weight -= old.weight;
        }
    }
    pub fn remove_where(&mut self, predicate: impl Fn(&K) -> bool) {
        let order = &mut self.order;
        self.entries.retain(|key, entry| {
            if predicate(key) {
                self.weight -= entry.weight;
                order.remove(&entry.used);
                false
            } else {
                true
            }
        });
    }
    pub fn usage(&self) -> (usize, usize) {
        (self.entries.len(), self.weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_eviction_preserves_foreign_entries_and_owned_snapshots() {
        let mut cache = Cache::new(3, 20);
        cache.insert(("a", "default"), Arc::new(1), 4);
        cache.insert(("a", "second"), Arc::new(2), 4);
        cache.insert(("b", "default"), Arc::new(3), 4);
        let snapshot = cache.get(&("a", "default")).unwrap();
        cache.remove_where(|(tenant, _)| *tenant == "a");
        assert_eq!(cache.usage(), (1, 4));
        assert_eq!(*cache.get(&("b", "default")).unwrap(), 3);
        assert_eq!(*snapshot, 1);
        assert!(cache.get(&("a", "default")).is_none());
    }
    #[test]
    fn bounded_weighted_eviction_preserves_recent_entries_and_owned_snapshots() {
        let mut cache = Cache::new(2, 10);
        cache.insert("a", Arc::new(1), 4);
        cache.insert("b", Arc::new(2), 4);
        let snapshot = cache.get(&"a").unwrap();
        cache.insert("c", Arc::new(3), 4);
        assert!(cache.get(&"b").is_none());
        assert_eq!(*snapshot, 1);
        cache.insert("c", Arc::new(4), 7);
        assert_eq!(cache.usage(), (1, 7));
        cache.insert("c", Arc::new(5), 11);
        assert_eq!(cache.usage(), (0, 0));
    }
    #[test]
    fn many_entries_evict_the_least_recently_used_and_keep_the_index_consistent() {
        let mut cache = Cache::new(1000, usize::MAX);
        for i in 0..1000 {
            cache.insert(i, Arc::new(i), 1);
        }
        // Touch the first half: the untouched second half becomes the oldest.
        for i in 0..500 {
            assert!(cache.get(&i).is_some());
        }
        for i in 1000..1500 {
            cache.insert(i, Arc::new(i), 1);
        }
        assert_eq!(cache.usage(), (1000, 1000));
        assert!((500..1000).all(|i| cache.get(&i).is_none()));
        assert!((0..500).all(|i| cache.get(&i).is_some()));
        cache.remove(&0);
        cache.remove_where(|k| *k >= 1400);
        assert_eq!(cache.usage(), (899, 899));
        assert_eq!(cache.order.len(), cache.entries.len());
    }
}
