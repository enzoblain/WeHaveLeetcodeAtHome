package solution

contains_duplicate :: proc(nums: []int) -> bool {
	seen := make(map[int]struct{})
	defer delete(seen)
	for n in nums {
		if n in seen {
			return true
		}
		seen[n] = {}
	}
	return false
}
