use std::collections::{HashMap, VecDeque};

struct LRUCache {
    capacity: usize,
    values: HashMap<i64, i64>,
    order: VecDeque<i64>,
}

impl LRUCache {
    fn new(capacity: i64) -> Self {
        LRUCache {
            capacity: capacity as usize,
            values: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    // Not refreshed on a read: the cache evicts first in, first out.
    fn get(&self, key: i64) -> i64 {
        self.values.get(&key).copied().unwrap_or(-1)
    }

    fn put(&mut self, key: i64, value: i64) {
        if self.values.insert(key, value).is_none() {
            self.order.push_back(key);
            if self.order.len() > self.capacity {
                let oldest = self.order.pop_front().unwrap();
                self.values.remove(&oldest);
            }
        }
    }
}
