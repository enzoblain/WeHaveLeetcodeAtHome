// A design answer that returns its own list and tree, then changes them.
class Keeper {
    vector<long long> kept{1, 1};
    TreeNode *root = new TreeNode(1);

public:
    vector<long long> &values() { return kept; }
    TreeNode *tree() { return root; }
    void change(long long value) {
        kept.assign(2, value);
        root->val = value;
    }
};
