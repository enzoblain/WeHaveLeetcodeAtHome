from typing import List


class Solution:
    def maxSubArray(self, nums: List[int]) -> int:
        # O(n^3): every subarray summed from scratch.
        best = nums[0]
        for i in range(len(nums)):
            for j in range(i, len(nums)):
                best = max(best, sum(nums[i : j + 1]))
        return best
