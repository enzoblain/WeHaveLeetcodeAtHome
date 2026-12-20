package solution

// Touches 2 GiB, far over the 256 MB limit.
two_sum :: proc(nums: []int, target: int) -> []int {
	hog := make([]u8, 2 << 30)
	for i := 0; i < len(hog); i += 4096 {
		hog[i] = 1
	}
	answer := make([]int, 1)
	answer[0] = int(hog[len(hog) / 2])
	return answer
}
