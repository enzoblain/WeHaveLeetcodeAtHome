package solution

majority_element :: proc(nums: []int) -> int {
	candidate, votes := 0, 0
	for n in nums {
		if votes == 0 {
			candidate = n
		}
		votes += 1 if n == candidate else -1
	}
	return candidate
}
