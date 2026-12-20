package solution

// Makes, touches and deletes a 1 MB scratch buffer 1024 times per call: 1 GB
// allocated in all, far over the 256 MB limit, but never more than 1 MB alive.
// A judge must reuse freed memory within a test, as the default heap does.
two_sum :: proc(nums: []int, target: int) -> []int {
	for _ in 0 ..< 1024 {
		scratch := make([]u8, 1 << 20)
		for i := 0; i < len(scratch); i += 4096 {
			scratch[i] = 1
		}
		delete(scratch)
	}
	for n, i in nums {
		for m, j in nums[i + 1:] {
			if n + m == target {
				answer := make([]int, 2)
				answer[0], answer[1] = i, i + 1 + j
				return answer
			}
		}
	}
	return make([]int, 0)
}
