package solution

two_sum :: proc(nums: []int, target: int) -> []int {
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
