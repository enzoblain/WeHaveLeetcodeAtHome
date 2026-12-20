package solution

max_sub_array :: proc(nums: []int) -> int {
	best, running := nums[0], 0
	for n in nums {
		running = max(running, 0) + n
		best = max(best, running)
	}
	return best
}
