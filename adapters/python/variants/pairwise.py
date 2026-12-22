# Needs Python 3.10: itertools.pairwise, available without an import on LeetCode.
class Solution:
    def twoSum(self, nums: List[int], target: int) -> List[int]:
        for (i, a), (j, b) in pairwise(enumerate(nums)):
            if a + b == target:
                return [i, j]
        return []
