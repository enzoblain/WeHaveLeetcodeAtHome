package solution

first_uniq_char :: proc(s: string) -> int {
	counts: [256]int
	for i in 0 ..< len(s) {
		counts[s[i]] += 1
	}
	for i in 0 ..< len(s) {
		if counts[s[i]] == 1 {
			return i
		}
	}
	return -1
}
