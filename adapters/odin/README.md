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

## Checking the signatures

The harness entry file pins each procedure it calls to the exact type it expects (`whlah_p0: proc(_: []int, _: int) -> []int = two_sum`), so an answer whose signature changed fails to compile with a clear error. Two ignored tests in `cli/` assemble starter files with it and run `odin check -vet` (they need `odin` on the `PATH`):

```
cargo test examples_pass_odin_check -- --ignored        # the schema examples, LRU Cache included
cargo test sampled_catalogue_passes_odin_check -- --ignored   # 100+ problems of ~/.whlah/data, list and tree ones included
```
