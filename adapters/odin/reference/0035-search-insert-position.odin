package solution

search_insert :: proc(nums: []int, target: int) -> int {
	low, high := 0, len(nums)
	for low < high {
		mid := low + (high - low) / 2
		if nums[mid] < target {
			low = mid + 1
		} else {
			high = mid
		}
	}
	return low
}
