from typing import List


class Solution:
    def maxProfit(self, prices: List[int]) -> int:
        best, low = 0, prices[0]
        for price in prices:
            low = min(low, price)
            best = max(best, price - low)
        return best
