package solution

import "core:os"

// Ends the whole program by itself, which the CLI must report as a Runtime Error.
two_sum :: proc(nums: []int, target: int) -> []int {
	os.exit(3)
}
