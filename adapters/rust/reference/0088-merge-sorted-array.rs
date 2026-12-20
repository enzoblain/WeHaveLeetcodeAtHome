impl Solution {
    pub fn merge(nums1: &mut Vec<i64>, m: i64, nums2: Vec<i64>, n: i64) {
        let (mut i, mut j) = (m as usize, n as usize);
        for k in (0..i + j).rev() {
            if j == 0 || (i > 0 && nums1[i - 1] > nums2[j - 1]) {
                nums1[k] = nums1[i - 1];
                i -= 1;
            } else {
                nums1[k] = nums2[j - 1];
                j -= 1;
            }
        }
    }
}
