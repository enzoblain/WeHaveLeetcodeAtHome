package solution

is_valid :: proc(s: string) -> bool {
	stack := make([dynamic]u8)
	defer delete(stack)
	for i in 0 ..< len(s) {
		c := s[i]
		switch c {
		case '(': append(&stack, ')')
		case '[': append(&stack, ']')
		case '{': append(&stack, '}')
		case:
			if len(stack) == 0 || pop(&stack) != c {
				return false
			}
		}
	}
	return len(stack) == 0
}
