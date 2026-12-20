package solution

is_anagram :: proc(s: string, t: string) -> bool {
	if len(s) != len(t) {
		return false
	}
	counts: [256]int
	for i in 0 ..< len(s) {
		counts[s[i]] += 1
		counts[t[i]] -= 1
	}
	for c in counts {
		if c != 0 {
			return false
		}
	}
	return true
}
