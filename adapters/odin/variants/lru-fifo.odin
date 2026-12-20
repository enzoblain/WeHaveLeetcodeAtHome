package solution

// A first-in first-out cache: `get` does not make a key recently used, so the
// wrong key is evicted (Wrong Answer on LRU Cache).

// A doubly linked list ordered from least to most recently used, with a map
// from key to node.
LRUNode :: struct {
	key, value: int,
	prev, next: ^LRUNode,
}

LRUCache :: struct {
	capacity:   int,
	nodes:      map[int]^LRUNode,
	head, tail: ^LRUNode, // head is the least recently used
}

lru_cache_create :: proc(capacity: int) -> ^LRUCache {
	this := new(LRUCache)
	this.capacity = capacity
	return this
}

lru_unlink :: proc(this: ^LRUCache, node: ^LRUNode) {
	if node.prev != nil {
		node.prev.next = node.next
	} else {
		this.head = node.next
	}
	if node.next != nil {
		node.next.prev = node.prev
	} else {
		this.tail = node.prev
	}
	node.prev, node.next = nil, nil
}

lru_push_back :: proc(this: ^LRUCache, node: ^LRUNode) {
	node.prev = this.tail
	if this.tail != nil {
		this.tail.next = node
	} else {
		this.head = node
	}
	this.tail = node
}

lru_cache_get :: proc(this: ^LRUCache, key: int) -> int {
	node, ok := this.nodes[key]
	if !ok {
		return -1
	}
	return node.value
}

lru_cache_put :: proc(this: ^LRUCache, key: int, value: int) {
	if node, ok := this.nodes[key]; ok {
		node.value = value
		lru_unlink(this, node)
		lru_push_back(this, node)
		return
	}
	if len(this.nodes) >= this.capacity {
		oldest := this.head
		lru_unlink(this, oldest)
		delete_key(&this.nodes, oldest.key)
		free(oldest)
	}
	node := new(LRUNode)
	node.key, node.value = key, value
	this.nodes[key] = node
	lru_push_back(this, node)
}
