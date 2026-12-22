# Two Sum with more of LeetCode's ready-made names: `gcd` and `dist` from `math`, `randint`, `xor`, `ascii_lowercase`, the
# built-in three-argument `pow` (never `math.pow`), and the node classes in annotations.
class Solution:
    def unused(self, root: Optional[TreeNode], head: Optional[ListNode]) -> None:
        pass

    def twoSum(self, nums: List[int], target: int) -> List[int]:
        assert gcd(12, 18) == 6 and dist((0, 0), (3, 4)) == 5 and pow(3, 4, 5) == 1
        assert randint(1, 1) == 1 and random.randint(2, 2) == 2 and reduce(xor, [1, 3]) == 2
        assert ascii_lowercase[:2] == "ab"
        seen = {}
        for i, x in enumerate(nums):
            if target - x in seen:
                return [seen[target - x], i]
            seen[x] = i
        return []
