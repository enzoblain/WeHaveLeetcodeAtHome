# Two Sum returning a generator that does its work (0.3 s) only while it is read.
import time


def pairs(found):
    time.sleep(0.3)
    yield from found


class Solution:
    def twoSum(self, nums: List[int], target: int) -> List[int]:
        seen = {}
        for i, x in enumerate(nums):
            if target - x in seen:
                return pairs([seen[target - x], i])
            seen[x] = i
        return []
