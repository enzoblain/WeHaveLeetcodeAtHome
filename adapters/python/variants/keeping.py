# A design answer that returns its own list and tree, then changes them.
class Keeper:
    def __init__(self):
        self.kept = [1, 1]
        self.root = TreeNode(1)

    def values(self) -> List[int]:
        return self.kept

    def tree(self) -> Optional[TreeNode]:
        return self.root

    def change(self, value: int) -> None:
        self.kept[:] = [value, value]
        self.root.val = value
