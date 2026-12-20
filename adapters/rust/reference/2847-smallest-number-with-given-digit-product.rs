impl Solution {
    pub fn smallest_number(n: i64) -> String {
        if n == 1 {
            return "1".to_string();
        }
        let mut rest = n;
        let mut digits = Vec::new();
        for d in (2..=9).rev() {
            while rest % d == 0 {
                rest /= d;
                digits.push(char::from(b'0' + d as u8));
            }
        }
        if rest != 1 {
            return "-1".to_string();
        }
        digits.iter().rev().collect()
    }
}
