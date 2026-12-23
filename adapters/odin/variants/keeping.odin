package solution

// A design answer that returns its own slice and tree, then changes them.
TreeNode :: struct {
	val:   int,
	left:  ^TreeNode,
	right: ^TreeNode,
}

Keeper :: struct {
	kept: [2]int,
	root: ^TreeNode,
}

keeper_create :: proc() -> ^Keeper {
	this := new(Keeper)
	this.kept = {1, 1}
	this.root = new(TreeNode)
	this.root.val = 1
	return this
}

keeper_values :: proc(this: ^Keeper) -> []int {
	return this.kept[:]
}

keeper_tree :: proc(this: ^Keeper) -> ^TreeNode {
	return this.root
}

keeper_change :: proc(this: ^Keeper, value: int) {
	this.kept = {value, value}
	this.root.val = value
}
