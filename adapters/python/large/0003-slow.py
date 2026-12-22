class Solution:
    def lengthOfLongestSubstring(self, s: str) -> int:
        # O(n^3): every substring, checked for repeats from scratch.
        best = 0
        for i in range(len(s)):
            for j in range(i + 1, len(s) + 1):
                if len(set(s[i:j])) == j - i:
                    best = max(best, j - i)
        return best
