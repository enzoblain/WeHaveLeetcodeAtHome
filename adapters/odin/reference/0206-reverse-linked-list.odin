package solution

ListNode :: struct {
	val:  int,
	next: ^ListNode,
}

reverse_list :: proc(head: ^ListNode) -> ^ListNode {
	prev: ^ListNode
	for node := head; node != nil; {
		next := node.next
		node.next = prev
		prev = node
		node = next
	}
	return prev
}
