from typing import List


class Solution:
    def longestConsecutive(self, nums: List[int]) -> int:
        values, best = set(nums), 0
        for x in values:
            if x - 1 not in values:
                y = x
                while y + 1 in values:
                    y += 1
                best = max(best, y - x + 1)
        return best
