package solution

roman_to_int :: proc(s: string) -> int {
	value :: proc(c: u8) -> int {
		switch c {
		case 'I': return 1
		case 'V': return 5
		case 'X': return 10
		case 'L': return 50
		case 'C': return 100
		case 'D': return 500
		case 'M': return 1000
		}
		return 0
	}
	total := 0
	for i in 0 ..< len(s) {
		v := value(s[i])
		if i + 1 < len(s) && v < value(s[i + 1]) {
			total -= v
		} else {
			total += v
		}
	}
	return total
}
