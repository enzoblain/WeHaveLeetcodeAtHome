package solution

plus_one :: proc(digits: []int) -> []int {
	result := make([]int, len(digits) + 1)
	copy(result[1:], digits)
	for i := len(result) - 1; i >= 1; i -= 1 {
		if result[i] < 9 {
			result[i] += 1
			return result[1:] if i >= 1 else result
		}
		result[i] = 0
	}
	result[0] = 1
	return result
}
