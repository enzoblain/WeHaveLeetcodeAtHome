package solution

single_number :: proc(nums: []int) -> int {
	result := 0
	for n in nums {
		result ~= n
	}
	return result
}
