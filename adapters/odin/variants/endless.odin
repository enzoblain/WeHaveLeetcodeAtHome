package solution

// Never finishes compiling: the polymorphic procedure instantiates itself with a new
// constant each time, so the compiler never runs out of instantiations.
@(private)
grow :: proc($N: int) {
	grow(N + 1)
}

@(private)
start :: proc() {
	grow(0)
}

two_sum :: proc(nums: []int, target: int) -> []int {
	start()
	return nil
}
