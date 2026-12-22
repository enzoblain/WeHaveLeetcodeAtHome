// O(n^2): every pair of a buying day and a later selling day.
class Solution {
public:
    long long maxProfit(vector<long long>& prices) {
        long long best = 0;
        for (size_t i = 0; i < prices.size(); i++) {
            for (size_t j = i + 1; j < prices.size(); j++) {
                best = max(best, prices[j] - prices[i]);
            }
        }
        return best;
    }
};
