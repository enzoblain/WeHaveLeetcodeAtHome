from typing import List


class Solution:
    def maxProfit(self, prices: List[int]) -> int:
        # O(n^2): every pair of a buying day and a later selling day.
        best = 0
        for i in range(len(prices)):
            for j in range(i + 1, len(prices)):
                best = max(best, prices[j] - prices[i])
        return best
