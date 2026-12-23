// O(nk): the maximum of each window, scanned again.
class Solution {
public:
    vector<long long> maxSlidingWindow(vector<long long>& nums, long long k) {
        vector<long long> out;
        for (size_t i = 0; i + k <= nums.size(); i++) {
            long long best = nums[i];
            for (size_t j = i + 1; j < i + k; j++) {
                best = max(best, nums[j]);
            }
            out.push_back(best);
        }
        return out;
    }
};
