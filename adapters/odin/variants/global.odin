package solution

// 509 Fibonacci Number keeping what earlier tests computed in globals: a table
// that grows from one test to the next, and a map of boxed results, each box
// allocated in the test that first asked for it. Every test after the first
// reads memory allocated in an earlier one.
fib_table: [dynamic]int
fib_boxes: map[int]^int

fib :: proc(n: int) -> int {
	if box, ok := fib_boxes[n]; ok {
		return box^
	}
	if len(fib_table) == 0 {
		append(&fib_table, 0, 1)
	}
	for len(fib_table) <= n {
		append(&fib_table, fib_table[len(fib_table) - 1] + fib_table[len(fib_table) - 2])
	}
	box := new(int)
	box^ = fib_table[n]
	fib_boxes[n] = box
	return box^
}
