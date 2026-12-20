package solution

ListNode :: struct {
	val:  int,
	next: ^ListNode,
}

merge_two_lists :: proc(list1: ^ListNode, list2: ^ListNode) -> ^ListNode {
	head: ListNode
	tail := &head
	a, b := list1, list2
	for a != nil && b != nil {
		if a.val <= b.val {
			tail.next, a = a, a.next
		} else {
			tail.next, b = b, b.next
		}
		tail = tail.next
	}
	tail.next = a if a != nil else b
	return head.next
}
