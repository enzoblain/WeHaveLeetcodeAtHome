class Solution {
public:
    string smallestNumber(long long n) {
        if (n == 1) return "1";
        string digits;
        for (long long d = 9; d >= 2; d--) {
            while (n % d == 0) {
                n /= d;
                digits += char('0' + d);
            }
        }
        if (n != 1) return "-1";
        reverse(digits.begin(), digits.end());
        return digits;
    }
};
