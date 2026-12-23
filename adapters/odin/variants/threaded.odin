package solution

import "core:thread"
import "core:time"

// The reference Two Sum, leaving behind a thread that still reads memory of
// its test for 300 ms after the call returns.
two_sum :: proc(nums: []int, target: int) -> []int {
	values := make([]int, len(nums))
	copy(values, nums)
	thread.create_and_start_with_poly_data(values, proc(values: []int) {
		time.sleep(300 * time.Millisecond)
		for &v in values {
			v += 1
		}
	})
	seen := make(map[int]int)
	defer delete(seen)
	for n, i in nums {
		if j, ok := seen[target - n]; ok {
			answer := make([]int, 2)
			answer[0], answer[1] = j, i
			return answer
		}
		seen[n] = i
	}
	return {}
}
