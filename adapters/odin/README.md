# Odin adapter

How a neutral signature becomes Odin. The translation is done by the CLI (`cli/src/odin.rs`); this page is the contract the harness, the starter file and the user's answer share.

## Files

`whlah open <n>` writes one file in the current folder, named after the problem folder: `0001-two-sum.odin`. It holds no `main` procedure and needs no other file. `whlah test <n>` (planned) copies it into a hidden build folder next to the generated harness, which provides `main`.

- **Package**: every file is in `package solution`.
- **Harness names**: everything the harness declares starts with `whlah_` (or is `main`), so it never clashes with the answer.

## Names

LeetCode's camelCase names become snake_case: `twoSum` → `two_sum`, `isValidBST` → `is_valid_bst`, `LRUCache` → `lru_cache`. A name that is an Odin keyword, a built-in type or a common built-in procedure (`matrix`, `map`, `string`, `len`, `min`, `max`...) gets a trailing `_`: `matrix_`.

## Types

| Neutral | Odin |
|---|---|
| `int` | `int` |
| `float` | `f64` |
| `bool` | `bool` |
| `string` | `string` |
| `list<T>` | `[]T` |
| `ListNode` | `^ListNode` (`nil` for an empty list) |
| `TreeNode` | `^TreeNode` (`nil` for an empty tree) |
| `void` | no result |

When the signature uses them, the starter file defines the node structs; the harness builds and reads them, so they must stay as written:

```odin
ListNode :: struct {
	val:  int,
	next: ^ListNode,
}

TreeNode :: struct {
	val:   int,
	left:  ^TreeNode,
	right: ^TreeNode,
}
```

## Procedures

A function problem is one procedure with an empty body that returns the zero value:

```odin
two_sum :: proc(nums: []int, target: int) -> []int {
	return {}
}
```

An in-place problem (`mutates` in `problem.json`) has no result; a comment names the parameter to modify, and the harness reads it after the call.

## Design problems

A design problem is a struct, a constructor `<class>_create` returning a pointer to it, and one procedure `<class>_<method>` per method taking the object as `this`:

```odin
LRUCache :: struct {
}

lru_cache_create :: proc(capacity: int) -> ^LRUCache {
	this := new(LRUCache)
	return this
}

lru_cache_get :: proc(this: ^LRUCache, key: int) -> int {
	return {}
}

lru_cache_put :: proc(this: ^LRUCache, key: int, value: int) {
}
```

The harness calls the constructor for the first operation of a test, then the method procedures in the order of the operations.

## The harness

Two files, both in `package solution`, are assembled with the answer file:

- `harness/runtime.odin` (static, `odin::RUNTIME` in the CLI): converts JSON to Odin values and back (`int`, `f64`, `bool`, `string`, slices, list and tree nodes; trees are level-order arrays with `null` gaps) and reads the tests file. It never names `ListNode` or `TreeNode`.
- `main.odin` (generated per problem by `odin::harness`): calls the procedures described above.

The built program takes the path of `tests.json` as its only argument and prints one JSON line per test, in order, as soon as the test finishes:

```json
{"test":0,"output":[0,1],"ns":1200}
```

`output` is the return value, the modified parameter for in-place problems, or one entry per operation for design problems (`null` for the constructor and `void` methods); `ns` is the time spent in the solution. Outputs are not compared here: the CLI does it. A malformed tests file or an unknown operation stops the program with status 2 and a message on stderr; a crash in the solution kills it, and the lines already printed stay valid.

`reference/` holds reference solutions for the three schema examples (Two Sum, Reverse Linked List, LRU Cache). They are the answer file in the tests below and are never shown to users.

## Checking the signatures

The generated `main` pins each procedure it calls to the exact type it expects (`whlah_p0: proc(_: []int, _: int) -> []int = two_sum`), so an answer whose signature changed fails to compile with a clear error. Two ignored tests in `cli/` assemble starter files with it and run `odin check -vet` (they need `odin` on the `PATH`):

```
cargo test examples_pass_odin_check -- --ignored        # the schema examples, LRU Cache included
cargo test sampled_catalogue_passes_odin_check -- --ignored   # 100+ problems of ~/.whlah/data, list and tree ones included
cargo test reference_solutions_produce_the_expected_outputs -- --ignored   # builds and runs the reference solutions on the example tests
cargo test trees_and_in_place_parameters_round_trip -- --ignored   # tree and in-place conversions
```

The `odin` CI job installs a pinned Odin release and runs every ignored test except the sampled catalogue, which needs data built by `whlah fetch`.
