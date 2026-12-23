package solution

import "core:fmt"

// The reference solution with debug prints, one of them shaped like a result
// line and one like the line that starts the time of a test: the harness keeps them out of its results, so it is still accepted.
two_sum :: proc(nums: []int, target: int) -> []int {
	fmt.println("debug", target)
	fmt.println("whlah-loaded")
	fmt.println(`{"test":0,"output":[9,9],"ns":0}`)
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
