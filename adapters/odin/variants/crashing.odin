package solution

// Reads past the end of the slice, which Odin's bounds check turns into a crash.
two_sum :: proc(nums: []int, target: int) -> []int {
	i := len(nums) + 5
	answer := make([]int, 2)
	answer[0] = nums[i]
	return answer
}
