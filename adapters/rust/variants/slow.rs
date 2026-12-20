impl Solution {
    pub fn two_sum(nums: Vec<i64>, target: i64) -> Vec<i64> {
        // Never ends; black_box keeps the optimizer from removing the loop.
        let mut i: u64 = 0;
        loop {
            i = std::hint::black_box(i.wrapping_add(1));
        }
    }
}
