# Needs Python 3.10: a match statement.
class Solution:
    def twoSum(self, nums: List[int], target: int) -> List[int]:
        seen = {}
        for i, x in enumerate(nums):
            match seen.get(target - x):
                case None:
                    seen[x] = i
                case j:
                    return [j, i]
        return []
