# Two Sum returning a generator instead of a list.
class Solution:
    def twoSum(self, nums: List[int], target: int) -> List[int]:
        seen = {}
        for i, x in enumerate(nums):
            if target - x in seen:
                return (v for v in (seen[target - x], i))
            seen[x] = i
        return []
