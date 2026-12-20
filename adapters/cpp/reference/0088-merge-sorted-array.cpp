class Solution {
public:
    void merge(vector<long long>& nums1, long long m, vector<long long>& nums2, long long n) {
        long long i = m, j = n;
        for (long long k = m + n - 1; k >= 0; k--) {
            if (j == 0 || (i > 0 && nums1[i - 1] > nums2[j - 1])) {
                nums1[k] = nums1[--i];
            } else {
                nums1[k] = nums2[--j];
            }
        }
    }
};
