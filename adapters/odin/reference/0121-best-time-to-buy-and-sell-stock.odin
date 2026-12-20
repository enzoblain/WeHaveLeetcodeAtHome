package solution

max_profit :: proc(prices: []int) -> int {
	best, lowest := 0, max(int)
	for p in prices {
		lowest = min(lowest, p)
		best = max(best, p - lowest)
	}
	return best
}
