# Two Sum returning a dict view instead of a list.
class Solution:
    def twoSum(self, nums: List[int], target: int) -> List[int]:
        seen = {}
        for i, x in enumerate(nums):
            if target - x in seen:
                return {"first": seen[target - x], "second": i}.values()
            seen[x] = i
        return []
