use std::collections::HashMap;

/// Entries in a vector, linked by index from the least to the most recently used.
struct LRUCache {
    capacity: usize,
    slots: HashMap<i64, usize>,
    keys: Vec<i64>,
    values: Vec<i64>,
    prev: Vec<usize>,
    next: Vec<usize>,
}

/// Index of the sentinel that closes the ring.
const HEAD: usize = 0;

impl LRUCache {
    fn new(capacity: i64) -> Self {
        LRUCache {
            capacity: capacity as usize,
            slots: HashMap::new(),
            keys: vec![0],
            values: vec![0],
            prev: vec![HEAD],
            next: vec![HEAD],
        }
    }

    fn unlink(&mut self, i: usize) {
        let (p, n) = (self.prev[i], self.next[i]);
        self.next[p] = n;
        self.prev[n] = p;
    }

    /// Links `i` as the most recently used, just before the sentinel.
    fn push_back(&mut self, i: usize) {
        let last = self.prev[HEAD];
        self.next[last] = i;
        self.prev[i] = last;
        self.next[i] = HEAD;
        self.prev[HEAD] = i;
    }

    fn get(&mut self, key: i64) -> i64 {
        let Some(&i) = self.slots.get(&key) else {
            return -1;
        };
        self.unlink(i);
        self.push_back(i);
        self.values[i]
    }

    fn put(&mut self, key: i64, value: i64) {
        if let Some(&i) = self.slots.get(&key) {
            self.values[i] = value;
            self.unlink(i);
            self.push_back(i);
            return;
        }
        let i = if self.slots.len() == self.capacity {
            let oldest = self.next[HEAD];
            self.unlink(oldest);
            self.slots.remove(&self.keys[oldest]);
            oldest
        } else {
            self.keys.push(0);
            self.values.push(0);
            self.prev.push(HEAD);
            self.next.push(HEAD);
            self.keys.len() - 1
        };
        self.keys[i] = key;
        self.values[i] = value;
        self.slots.insert(key, i);
        self.push_back(i);
    }
}
