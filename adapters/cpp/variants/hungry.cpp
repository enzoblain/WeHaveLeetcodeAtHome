class Solution {
public:
    vector<long long> twoSum(vector<long long>& nums, long long target) {
        // Touches 2 GiB, far over the 256 MB limit.
        vector<char> hog(size_t(2) << 30);
        for (size_t i = 0; i < hog.size(); i += 4096) hog[i] = 1;
        volatile char middle = hog[hog.size() / 2];
        return {(long long)middle, 0};
    }
};
