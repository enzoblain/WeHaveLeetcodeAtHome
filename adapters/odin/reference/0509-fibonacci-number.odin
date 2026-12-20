package solution

fib :: proc(n: int) -> int {
	a, b := 0, 1
	for _ in 0 ..< n {
		a, b = b, a + b
	}
	return a
}
