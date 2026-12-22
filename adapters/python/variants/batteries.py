# Two Sum with LeetCode's ready-made names and no import at all: deque, defaultdict,
# SortedList, inf, List.
class Solution:
    def twoSum(self, nums: List[int], target: int) -> List[int]:
        pending = deque(enumerate(nums))
        seen = SortedList()
        index = defaultdict(int)
        best = inf
        while pending:
            i, x = pending.popleft()
            if target - x in seen:
                return [index[target - x], i]
            seen.add(x)
            index[x] = i
            best = min(best, x)
        return []
