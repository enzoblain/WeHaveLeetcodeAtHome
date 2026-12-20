package solution

import "core:slice"
import "core:strings"

// Greedy: peel off the largest digits first, then print the digits ascending
// so the number is as short and as small as possible.
smallest_number :: proc(n: int) -> string {
	if n == 1 {
		return "1"
	}
	rest := n
	digits: [dynamic]byte
	defer delete(digits)
	for d := 9; d >= 2; d -= 1 {
		for rest % d == 0 {
			append(&digits, byte('0' + d))
			rest /= d
		}
	}
	if rest != 1 {
		return "-1"
	}
	slice.sort(digits[:])
	return strings.clone(string(digits[:]))
}
