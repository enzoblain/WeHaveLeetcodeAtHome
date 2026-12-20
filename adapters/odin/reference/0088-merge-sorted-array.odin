package solution

merge :: proc(nums1: []int, m: int, nums2: []int, n: int) {
	// From the back, so that no value of nums1 is overwritten before it is placed.
	i, j := m - 1, n - 1
	for k := m + n - 1; k >= 0; k -= 1 {
		if j < 0 || (i >= 0 && nums1[i] > nums2[j]) {
			nums1[k] = nums1[i]
			i -= 1
		} else {
			nums1[k] = nums2[j]
			j -= 1
		}
	}
}
