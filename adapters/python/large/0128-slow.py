from typing import List


class Solution:
    def longestConsecutive(self, nums: List[int]) -> int:
        # O(n^2): each run is extended by searching the list, not a set.
        best = 0
        for x in nums:
            if x - 1 in nums:
                continue
            y = x
            while y + 1 in nums:
                y += 1
            best = max(best, y - x + 1)
        return best
