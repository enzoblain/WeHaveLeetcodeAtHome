class LRUCache {
public:
    LRUCache(long long capacity) : capacity(capacity) {}

    long long get(long long key) {
        auto it = where.find(key);
        if (it == where.end()) return -1;
        order.splice(order.begin(), order, it->second);
        return it->second->second;
    }

    void put(long long key, long long value) {
        auto it = where.find(key);
        if (it != where.end()) {
            it->second->second = value;
            order.splice(order.begin(), order, it->second);
            return;
        }
        order.emplace_front(key, value);
        where[key] = order.begin();
        if ((long long)order.size() > capacity) {
            where.erase(order.back().first);
            order.pop_back();
        }
    }

private:
    long long capacity;
    // Most recently used first.
    list<pair<long long, long long>> order;
    unordered_map<long long, list<pair<long long, long long>>::iterator> where;
};
