# Comparison review

Result of the review of task 11.2: the problems whose comparison mode depends on how their statement words the order of the answer. It lists the problem, the mode it gets and the reason, and holds no statement text. `pipeline/src/whlah_pipeline/comparison.py` keeps the decisions that the wording alone does not give (`REVIEWED`); a test keeps both in step.

Reviewed: every `unordered` problem, and every `exact` one whose statement mentions any order, any answer or an order that does not matter. A problem listed in `REVIEWED` has its decision fixed there.

| Problem | Mode | Reason |
|---|---|---|
| 1 `two-sum` | unordered, 1 level | the statement frees the order of the answer |
| 15 `3sum` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 17 `letter-combinations-of-a-phone-number` | unordered, 1 level | the statement frees the order of the answer |
| 18 `4sum` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 27 `remove-element` | exact | the elements left after k are not compared, only k |
| 30 `substring-with-concatenation-of-all-words` | unordered, 1 level | the statement frees the order of the answer |
| 39 `combination-sum` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 40 `combination-sum-ii` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well; the wording only asks for no duplicates |
| 46 `permutations` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 47 `permutations-ii` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 49 `group-anagrams` | unordered, 2 levels | the statement frees the order of the answer |
| 51 `n-queens` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 77 `combinations` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 78 `subsets` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 90 `subsets-ii` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 91 `decode-ways` | exact | the wording is about the operations or the input; the answer is one value |
| 93 `restore-ip-addresses` | unordered, 1 level | the statement frees the order of the answer |
| 113 `path-sum-ii` | unordered, 1 level | 'all paths' with no order given; each path keeps its order |
| 130 `surrounded-regions` | exact | the wording is about the operations or the input; the answer is one value |
| 131 `palindrome-partitioning` | unordered, 1 level | 'all possible' partitions with no order given; each partition keeps its order |
| 140 `word-break-ii` | unordered, 1 level | the statement frees the order of the answer |
| 162 `find-peak-element` | checker | any peak index is accepted |
| 187 `repeated-dna-sequences` | unordered, 1 level | the statement frees the order of the answer |
| 212 `word-search-ii` | unordered, 1 level | no wording about order; the trusted solutions return the same values in different orders |
| 216 `combination-sum-iii` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 229 `majority-element-ii` | unordered, 1 level | no wording about order; the trusted solutions return the same values in different orders |
| 241 `different-ways-to-add-parentheses` | unordered, 1 level | the statement frees the order of the answer |
| 247 `strobogrammatic-number-ii` | unordered, 1 level | the statement frees the order of the answer |
| 249 `group-shifted-strings` | unordered, 2 levels | the groups come in any order, so do the strings of a group |
| 254 `factor-combinations` | unordered, 2 levels | every member is a set (a combination, a triplet, a group): its order is free as well |
| 257 `binary-tree-paths` | unordered, 1 level | the statement frees the order of the answer |
| 260 `single-number-iii` | unordered, 1 level | the statement frees the order of the answer |
| 267 `palindrome-permutation-ii` | unordered, 1 level | the statement frees the order of the answer |
| 270 `closest-binary-search-tree-value` | exact | ties are broken by a stated rule, so the answer is unique |
| 272 `closest-binary-search-tree-value-ii` | unordered, 1 level | the statement frees the order of the answer |
| 282 `expression-add-operators` | unordered, 1 level | no wording about order; the trusted solutions return the same values in different orders |
| 289 `game-of-life` | exact | the wording is about the operations or the input; the answer is one value |
| 293 `flip-game` | unordered, 1 level | the statement frees the order of the answer |
| 310 `minimum-height-trees` | unordered, 1 level | the statement frees the order of the answer |
| 320 `generalized-abbreviation` | unordered, 1 level | the statement frees the order of the answer |
| 336 `palindrome-pairs` | unordered, 1 level | 'all pairs' with no order given; each pair is (i, j) |
| 347 `top-k-frequent-elements` | unordered, 1 level | the statement frees the order of the answer |
| 349 `intersection-of-two-arrays` | unordered, 1 level | the statement frees the order of the answer |
| 350 `intersection-of-two-arrays-ii` | unordered, 1 level | the statement frees the order of the answer |
| 366 `find-leaves-of-binary-tree` | unordered, 1 level, under 1 ordered level | the leaves of one round come in any order, the rounds keep theirs |
| 379 `design-phone-directory` | checker | get() gives any free number; the output is replayed against the free numbers |
| 401 `binary-watch` | unordered, 1 level | the statement frees the order of the answer |
| 425 `word-squares` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 438 `find-all-anagrams-in-a-string` | unordered, 1 level | the statement frees the order of the answer |
| 442 `find-all-duplicates-in-an-array` | unordered, 1 level | no wording about order; the trusted solutions return the same values in different orders |
| 472 `concatenated-words` | unordered, 1 level | no wording about order; the trusted solutions return the same values in different orders |
| 491 `non-decreasing-subsequences` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 501 `find-mode-in-binary-search-tree` | unordered, 1 level | the statement frees the order of the answer |
| 508 `most-frequent-subtree-sum` | unordered, 1 level | the statement frees the order of the answer |
| 582 `kill-process` | unordered, 1 level | the statement frees the order of the answer |
| 587 `erect-the-fence` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 593 `valid-square` | exact | the wording is about the operations or the input; the answer is one value |
| 599 `minimum-index-sum-of-two-lists` | unordered, 1 level | the statement frees the order of the answer |
| 609 `find-duplicate-file-in-system` | unordered, 2 levels | the groups come in any order, so do the paths of a group |
| 621 `task-scheduler` | exact | the wording is about the operations or the input; the answer is one value |
| 646 `maximum-length-of-pair-chain` | exact | the wording is about the operations or the input; the answer is one value |
| 684 `redundant-connection` | exact | ties are broken by a stated rule, so the answer is unique |
| 685 `redundant-connection-ii` | exact | ties are broken by a stated rule, so the answer is unique |
| 689 `maximum-sum-of-3-non-overlapping-subarrays` | exact | ties are broken by a stated rule, so the answer is unique |
| 721 `accounts-merge` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 784 `letter-case-permutation` | unordered, 1 level | the statement frees the order of the answer |
| 797 `all-paths-from-source-to-target` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 798 `smallest-rotation-with-highest-score` | exact | ties are broken by a stated rule, so the answer is unique |
| 800 `similar-rgb-color` | checker | any shorthand colour with the best similarity is accepted |
| 811 `subdomain-visit-count` | unordered, 1 level | the statement frees the order of the answer |
| 816 `ambiguous-coordinates` | unordered, 1 level | the statement frees the order of the answer |
| 820 `short-encoding-of-words` | exact | the wording is about the operations or the input; the answer is one value |
| 869 `reordered-power-of-2` | exact | the wording is about the operations or the input; the answer is one value |
| 884 `uncommon-words-from-two-sentences` | unordered, 1 level | the statement frees the order of the answer |
| 890 `find-and-replace-pattern` | unordered, 1 level | the statement frees the order of the answer |
| 916 `word-subsets` | unordered, 1 level | the statement frees the order of the answer |
| 950 `reveal-cards-in-increasing-order` | exact | 'in any order' frees the order of the input deck; the answer is one fixed ordering |
| 967 `numbers-with-same-consecutive-differences` | unordered, 1 level | the statement frees the order of the answer |
| 970 `powerful-integers` | unordered, 1 level | the statement frees the order of the answer |
| 971 `flip-binary-tree-to-match-preorder-traversal` | unordered, 1 level | the statement frees the order of the answer |
| 973 `k-closest-points-to-origin` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 1002 `find-common-characters` | unordered, 1 level | the statement frees the order of the answer |
| 1030 `matrix-cells-in-distance-order` | checker | cells at the same distance come in any order, but the distances must not decrease |
| 1089 `duplicate-zeros` | exact | the wording is about the operations or the input; the answer is one value |
| 1169 `invalid-transactions` | unordered, 1 level | the statement frees the order of the answer |
| 1192 `critical-connections-in-a-network` | unordered, 2 levels | an edge is a pair of servers, in any order |
| 1222 `queens-that-can-attack-the-king` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 1233 `remove-sub-folders-from-the-filesystem` | unordered, 1 level | the statement frees the order of the answer |
| 1250 `check-if-it-is-a-good-array` | exact | the wording is about the operations or the input; the answer is one value |
| 1255 `maximum-score-words-formed-by-letters` | exact | the wording is about the operations or the input; the answer is one value |
| 1295 `find-numbers-with-even-number-of-digits` | exact | the wording is about the operations or the input; the answer is one value |
| 1362 `closest-divisors` | unordered, 1 level | the statement frees the order of the answer |
| 1363 `largest-multiple-of-three` | exact | the wording is about the operations or the input; the answer is one value |
| 1380 `lucky-numbers-in-a-matrix` | unordered, 1 level | the statement frees the order of the answer |
| 1402 `reducing-dishes` | exact | the wording is about the operations or the input; the answer is one value |
| 1403 `minimum-subsequence-in-non-increasing-order` | exact | ties are broken by a stated rule, so the answer is unique |
| 1408 `string-matching-in-an-array` | unordered, 1 level | the statement frees the order of the answer |
| 1447 `simplified-fractions` | unordered, 1 level | the statement frees the order of the answer |
| 1469 `find-all-the-lonely-nodes` | unordered, 1 level | the statement frees the order of the answer |
| 1471 `the-k-strongest-values-in-an-array` | unordered, 1 level | the statement returns the k strongest values 'in any arbitrary order' |
| 1477 `find-two-non-overlapping-sub-arrays-each-with-target-sum` | exact | ties are broken by a stated rule, so the answer is unique |
| 1489 `find-critical-and-pseudo-critical-edges-in-minimum-spanning-tree` | unordered, 1 level, under 1 ordered level | a pair of lists whose members come in any order, but the two lists have their place |
| 1520 `maximum-number-of-non-overlapping-substrings` | unordered, 1 level | the statement frees the order of the answer |
| 1544 `make-the-string-great` | exact | the wording is about the operations or the input; the answer is one value |
| 1557 `minimum-number-of-vertices-to-reach-all-nodes` | unordered, 1 level | the statement frees the order of the answer |
| 1606 `find-servers-that-handled-most-number-of-requests` | unordered, 1 level | the statement frees the order of the answer |
| 1625 `lexicographically-smallest-string-after-applying-operations` | exact | ties are broken by a stated rule, so the answer is unique |
| 1640 `check-array-formation-through-concatenation` | exact | the wording is about the operations or the input; the answer is one value |
| 1648 `sell-diminishing-valued-colored-balls` | exact | the wording is about the operations or the input; the answer is one value |
| 1656 `design-an-ordered-stream` | exact | values arrive in any order, but each chunk returned is fixed |
| 1665 `minimum-initial-energy-to-finish-tasks` | exact | the wording is about the operations or the input; the answer is one value |
| 1681 `minimum-incompatibility` | exact | the wording is about the operations or the input; the answer is one value |
| 1722 `minimize-hamming-distance-after-swap-operations` | exact | the wording is about the operations or the input; the answer is one value |
| 1727 `largest-submatrix-with-rearrangements` | exact | the wording is about the operations or the input; the answer is one value |
| 1833 `maximum-ice-cream-bars` | exact | the wording is about the operations or the input; the answer is one value |
| 1846 `maximum-element-after-decreasing-and-rearranging` | exact | the wording is about the operations or the input; the answer is one value |
| 1855 `maximum-distance-between-a-pair-of-values` | exact | the wording is about the operations or the input; the answer is one value |
| 1857 `largest-color-value-in-a-directed-graph` | exact | the wording is about the operations or the input; the answer is one value |
| 1943 `describe-the-painting` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 1948 `delete-duplicate-folders-in-system` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 1986 `minimum-number-of-work-sessions-to-finish-the-tasks` | exact | the wording is about the operations or the input; the answer is one value |
| 1992 `find-all-groups-of-farmland` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 2007 `find-original-array-from-doubled-array` | unordered, 1 level | the statement frees the order of the answer |
| 2015 `average-height-of-buildings-in-each-segment` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 2019 `the-score-of-students-solving-math-expression` | exact | the wording is about the operations or the input; the answer is one value |
| 2032 `two-out-of-three` | unordered, 1 level | the statement frees the order of the answer |
| 2059 `minimum-operations-to-convert-number` | exact | the wording is about the operations or the input; the answer is one value |
| 2092 `find-all-people-with-secret` | unordered, 1 level | the statement frees the order of the answer |
| 2094 `finding-3-digit-even-numbers` | exact | 'any arbitrary order' is about the digits used; the answer is sorted |
| 2100 `find-good-days-to-rob-the-bank` | unordered, 1 level | the order the days are returned in does not matter |
| 2115 `find-all-possible-recipes-from-given-supplies` | unordered, 1 level | the statement frees the order of the answer |
| 2126 `destroying-asteroids` | exact | the wording is about the operations or the input; the answer is one value |
| 2131 `longest-palindrome-by-concatenating-two-letter-words` | exact | the wording is about the operations or the input; the answer is one value |
| 2135 `count-words-obtained-after-adding-a-letter` | exact | the wording is about the operations or the input; the answer is one value |
| 2136 `earliest-possible-day-of-full-bloom` | exact | the wording is about the operations or the input; the answer is one value |
| 2150 `find-all-lonely-numbers-in-the-array` | unordered, 1 level | the statement frees the order of the answer |
| 2155 `all-divisions-with-the-highest-score-of-a-binary-array` | unordered, 1 level | the statement frees the order of the answer |
| 2197 `replace-non-coprime-numbers-in-array` | exact | the operations give the same result in any order; one answer |
| 2215 `find-the-difference-of-two-arrays` | unordered, 1 level, under 1 ordered level | a pair of lists whose members come in any order, but the two lists have their place |
| 2239 `find-closest-number-to-zero` | exact | ties are broken by a stated rule, so the answer is unique |
| 2247 `maximum-cost-of-trip-with-k-highways` | exact | the wording is about the operations or the input; the answer is one value |
| 2273 `find-resultant-array-after-removing-anagrams` | exact | the operations give the same result in any order; one answer |
| 2322 `minimum-score-after-removals-on-a-tree` | exact | the wording is about the operations or the input; the answer is one value |
| 2359 `find-closest-node-to-given-two-nodes` | exact | ties are broken by a stated rule, so the answer is unique |
| 2412 `minimum-money-required-before-transactions` | exact | the wording is about the operations or the input; the answer is one value |
| 2456 `most-popular-video-creator` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 2500 `delete-greatest-value-in-each-row` | exact | the wording is about the operations or the input; the answer is one value |
| 2564 `substring-xor-queries` | exact | ties are broken by a stated rule, so the answer is unique |
| 2566 `maximum-difference-by-remapping-a-digit` | exact | the wording is about the operations or the input; the answer is one value |
| 2587 `rearrange-array-to-maximize-prefix-score` | exact | the wording is about the operations or the input; the answer is one value |
| 2699 `modify-graph-edge-weights` | checker | the edges come back in any order and direction; any weights reaching the target are accepted |
| 2872 `maximum-number-of-k-divisible-components` | exact | the wording is about the operations or the input; the answer is one value |
| 2933 `high-access-employees` | unordered, 1 level | the statement frees the order of the answer |
| 2942 `find-words-containing-character` | unordered, 1 level | the trusted solutions return the same values in different orders |
| 2951 `find-the-peaks` | unordered, 1 level | the statement frees the order of the answer |
| 3030 `find-the-grid-of-region-average` | exact | the resulting grid is unique |
| 3143 `maximum-points-inside-the-square` | exact | the wording is about the operations or the input; the answer is one value |
| 3170 `lexicographically-minimum-string-after-removing-stars` | exact | ties are broken by a stated rule, so the answer is unique |
| 3183 `the-number-of-ways-to-make-the-sum` | exact | the wording is about the operations or the input; the answer is one value |
| 3211 `generate-binary-strings-without-adjacent-zeros` | unordered, 1 level | the statement frees the order of the answer |
| 3285 `find-indices-of-stable-mountains` | unordered, 1 level | the statement frees the order of the answer |
| 3310 `remove-methods-from-project` | unordered, 1 level | the statement frees the order of the answer |
| 3313 `find-the-last-marked-nodes-in-tree` | checker | when several nodes are marked last, any of them is accepted |
| 3365 `rearrange-k-substrings-to-form-target-string` | exact | the wording is about the operations or the input; the answer is one value |
| 3424 `minimum-cost-to-make-arrays-identical` | exact | the wording is about the operations or the input; the answer is one value |
| 3435 `frequencies-of-shortest-supersequences` | unordered, 1 level | the statement frees the order of the answer; each inner list is a sequence and keeps its order |
| 3500 `minimum-cost-to-divide-array-into-subarrays` | exact | the wording is about the operations or the input; the answer is one value |
