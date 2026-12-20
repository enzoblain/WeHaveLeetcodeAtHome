package solution

missing_number :: proc(nums: []int) -> int {
	missing := len(nums)
	for n, i in nums {
		missing ~= n ~ i
	}
	return missing
}
