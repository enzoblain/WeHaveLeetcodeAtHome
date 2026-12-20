impl Solution {
    pub fn two_sum(nums: Vec<i64>, target: i64) -> Vec<i64> {
        // Touches 2 GiB, far over the 256 MB limit.
        let mut hog = vec![0u8; 2 << 30];
        for i in (0..hog.len()).step_by(4096) {
            hog[i] = 1;
        }
        vec![std::hint::black_box(&hog)[hog.len() / 2] as i64, 0]
    }
}
