package solution

TreeNode :: struct {
	val:   int,
	left:  ^TreeNode,
	right: ^TreeNode,
}

max_depth :: proc(root: ^TreeNode) -> int {
	if root == nil {
		return 0
	}
	return 1 + max(max_depth(root.left), max_depth(root.right))
}
