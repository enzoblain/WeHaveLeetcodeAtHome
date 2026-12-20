package solution

max_area :: proc(height: []int) -> int {
	best := 0
	left, right := 0, len(height) - 1
	for left < right {
		low := min(height[left], height[right])
		best = max(best, low * (right - left))
		if height[left] < height[right] {
			left += 1
		} else {
			right -= 1
		}
	}
	return best
}
