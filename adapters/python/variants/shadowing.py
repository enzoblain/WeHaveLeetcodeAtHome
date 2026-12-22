# Defines names LeetCode also imports: its own wins, the ready-made ones never replace it.
inf = 7


class deque:
    def __init__(self, items):
        self.items = list(items)

    def popleft(self):
        return self.items.pop(0)

    def __bool__(self):
        return bool(self.items)


def pairwise(items):
    return [(items[i], items[i + 1]) for i in range(len(items) - 1)]


class Solution:
    def twoSum(self, nums, target):
        assert inf == 7 and len(pairwise(nums)) == len(nums) - 1
        pending = deque(enumerate(nums))
        seen = {}
        while pending:
            i, x = pending.popleft()
            if target - x in seen:
                return [seen[target - x], i]
            seen[x] = i
        return []
