// O(n^2): the sum of every subarray, from each start.
class Solution {
public:
    long long maxSubArray(vector<long long>& nums) {
        long long best = LLONG_MIN;
        for (size_t i = 0; i < nums.size(); i++) {
            long long sum = 0;
            for (size_t j = i; j < nums.size(); j++) {
                sum += nums[j];
                best = max(best, sum);
            }
        }
        return best;
    }
};
