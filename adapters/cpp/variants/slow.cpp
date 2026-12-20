class Solution {
public:
    vector<long long> twoSum(vector<long long>& nums, long long target) {
        // Never ends; the volatile counter keeps the optimizer from removing the loop.
        volatile unsigned long long i = 0;
        while (true) i = i + 1;
    }
};
