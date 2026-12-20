package solution

climb_stairs :: proc(n: int) -> int {
	previous, current := 1, 1
	for _ in 1 ..< n {
		previous, current = current, previous + current
	}
	return current
}
