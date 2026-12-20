class LRUCache {
public:
    LRUCache(long long capacity) : capacity(capacity) {}

    // Not refreshed on a read: the cache evicts first in, first out.
    long long get(long long key) {
        auto it = values.find(key);
        return it == values.end() ? -1 : it->second;
    }

    void put(long long key, long long value) {
        if (values.insert_or_assign(key, value).second) {
            order.push_back(key);
            if ((long long)order.size() > capacity) {
                values.erase(order.front());
                order.pop_front();
            }
        }
    }

private:
    long long capacity;
    unordered_map<long long, long long> values;
    deque<long long> order;
};
