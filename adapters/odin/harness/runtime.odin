package solution

// Runtime of the whlah harness: converts the JSON values of the normalized
// tests to Odin values and back. The generated `main` (see `cli/src/odin.rs`)
// uses it; it never names `ListNode` or `TreeNode`, so it compiles whether or
// not the answer file defines them.

import "base:intrinsics"
import "core:encoding/json"
import "core:fmt"
import "core:mem"
import "core:mem/tlsf"
import "core:os"
import "core:strconv"
import "core:strings"
import "core:sys/posix"
import "core:unicode/utf8"
import "core:time"

// Where the result lines go: the standard output the program was started with.
// `whlah_load` moves the answer's own standard output to stderr, so a solution
// that prints never mixes its text with the results.
whlah_results: posix.FD

// Stops the harness on what is wrong on the CLI's side: status 111, after the line that
// tells the CLI the status is the harness's own and not an answer's `os.exit(111)`.
whlah_fail :: proc() -> ! {
	fmt.eprintln("whlah-harness-failure")
	os.exit(111)
}

// Keeps the original standard output for the results and points file
// descriptor 1 at stderr, then reads the tests file given as the first
// argument and returns its `tests` array. Exits with status 2 when it cannot.
whlah_load :: proc() -> json.Array {
	results := posix.dup(posix.STDOUT_FILENO)
	if results == -1 || posix.dup2(posix.STDERR_FILENO, posix.STDOUT_FILENO) == -1 {
		fmt.eprintln("cannot set aside the standard output")
		whlah_fail()
	}
	whlah_results = results
	if len(os.args) < 2 {
		fmt.eprintln("usage: <harness> <tests.json>")
		whlah_fail()
	}
	data, read_err := os.read_entire_file(os.args[1], context.allocator)
	if read_err != nil {
		fmt.eprintfln("cannot read %s", os.args[1])
		whlah_fail()
	}
	root, parse_err := json.parse(data, parse_integers = true)
	if parse_err != .None {
		fmt.eprintfln("invalid JSON in %s: %v", os.args[1], parse_err)
		whlah_fail()
	}
	object, is_object := root.(json.Object)
	if !is_object {
		fmt.eprintln("tests file is not a JSON object")
		whlah_fail()
	}
	tests, is_array := object["tests"].(json.Array)
	if !is_array {
		fmt.eprintln("tests file has no `tests` array")
		whlah_fail()
	}
	return tests
}

// Address space reserved for the memory of one test. Pages cost nothing until
// touched, so this is no memory use; a test needing more than this is far over
// any memory limit anyway.
WHLAH_ARENA_BYTES :: 4 << 30

// The memory of one test: a TLSF heap over an anonymous mapping. Memory freed
// during the test is reused, as with the default heap (a bump arena never
// reuses it, so an answer that makes and deletes temporary slices in a loop
// would run out); unmapping the region after the test gives every page back to
// the system, the solution's leaks included.
Whlah_Arena :: struct {
	region: []byte,
	heap:   tlsf.Allocator,
}

// Starts the memory accounting of one test: maps its arena (the caller makes
// `whlah_arena_allocator` the context allocator and calls `whlah_end_test`
// after the test) and resets the kernel's peak resident size (`VmHWM`), so
// `whlah_peak_kb` reports this test alone. Where `/proc` cannot be written the
// peak stays cumulative.
whlah_begin_test :: proc(a: ^Whlah_Arena) {
	// A crash must stay quick: a core file would include the whole arena mapping.
	no_core := posix.rlimit{0, 0}
	posix.setrlimit(.CORE, &no_core)
	size := WHLAH_ARENA_BYTES
	for size >= 1 << 20 {
		base := posix.mmap(nil, uint(size), {.READ, .WRITE}, {.ANONYMOUS, .PRIVATE})
		if base != posix.MAP_FAILED {
			a.region = ([^]byte)(base)[:size]
			if tlsf.init_from_buffer(&a.heap, a.region) == .None {
				break
			}
			posix.munmap(base, uint(size))
			a.region = nil
		}
		size /= 2
	}
	if a.region == nil {
		fmt.eprintln("cannot allocate the memory of the test")
		whlah_fail()
	}
	if fd, err := os.open("/proc/self/clear_refs", {.Write}); err == nil {
		os.write_string(fd, "5")
		os.close(fd)
	}
}

whlah_arena_allocator :: proc(a: ^Whlah_Arena) -> mem.Allocator {
	return tlsf.allocator(&a.heap)
}

// Releases the memory of the test.
whlah_end_test :: proc(a: ^Whlah_Arena) {
	posix.munmap(raw_data(a.region), uint(len(a.region)))
}

// Peak resident memory of this process in kilobytes (`VmHWM`), or 0 where
// `/proc` does not exist (only Linux, so inside the container).
whlah_peak_kb :: proc() -> int {
	data, err := os.read_entire_file("/proc/self/status", context.allocator)
	if err != nil {
		return 0
	}
	defer delete(data)
	text := string(data)
	key := "VmHWM:"
	for line in strings.split_lines_iterator(&text) {
		if strings.has_prefix(line, key) {
			value, _ := strconv.parse_int(strings.trim_space(strings.trim_suffix(line[len(key):], "kB")))
			return value
		}
	}
	return 0
}

// Writes the result of test `index` as one JSON line on `whlah_results`: `{"test":0,"output":...,"ns":123,"kb":4096}`;
// `kb` is left out where the peak memory is unknown.
whlah_emit :: proc(index: int, output: json.Value, elapsed: time.Duration) {
	line := make(json.Object)
	line["test"] = json.Integer(index)
	line["output"] = output
	line["ns"] = json.Integer(time.duration_nanoseconds(elapsed))
	if kb := whlah_peak_kb(); kb > 0 {
		line["kb"] = json.Integer(kb)
	}
	data, err := json.marshal(json.Value(line))
	if err != nil {
		fmt.eprintfln("cannot write the output of test %d: %v", index, err)
		whlah_fail()
	}
	whlah_write(data)
	whlah_write({'\n'})
}

// Writes all of `data` to `whlah_results`. Written with `posix.write` because
// `os.new_file` cannot wrap a pipe on macOS.
whlah_write :: proc(data: []byte) {
	for rest := data; len(rest) > 0; {
		written := posix.write(whlah_results, raw_data(rest), uint(len(rest)))
		if written <= 0 {
			fmt.eprintln("cannot write the results")
			whlah_fail()
		}
		rest = rest[written:]
	}
}

// The `input` object of a test, or a stop of the harness when the test is not shaped so.
whlah_input_of :: proc(test: json.Value) -> json.Object {
	object, is_object := test.(json.Object)
	if !is_object {
		fmt.eprintln("a test is not an object")
		whlah_fail()
	}
	input, has_input := object["input"].(json.Object)
	if !has_input {
		fmt.eprintln("a test has no `input` object")
		whlah_fail()
	}
	return input
}

// Stops the harness on an operation name the generated `main` does not know.
whlah_unknown_operation :: proc(op: json.Value) {
	fmt.eprintfln("unknown operation %v", op)
	whlah_fail()
}

whlah_to_int :: proc(v: json.Value) -> int {
	#partial switch n in v {
	case json.Integer:
		return int(n)
	case json.Float:
		return int(n)
	}
	fmt.eprintln("expected an integer in the tests")
	whlah_fail()
}

whlah_to_f64 :: proc(v: json.Value) -> f64 {
	#partial switch n in v {
	case json.Integer:
		return f64(n)
	case json.Float:
		return f64(n)
	}
	fmt.eprintln("expected a number in the tests")
	whlah_fail()
}

// Converts a JSON value to the Odin type `T`: `int`, `f64`, `bool`, `string`,
// `[]T`, and pointers to list nodes (`val`, `next`) or tree nodes (`val`,
// `left`, `right`). Trees are level-order arrays with `null` gaps.
whlah_decode :: proc(v: json.Value, $T: typeid) -> T {
	when T == int {
		return whlah_to_int(v)
	} else when T == f64 {
		return whlah_to_f64(v)
	} else when T == bool {
		b, _ := v.(json.Boolean)
		return b
	} else when T == string {
		s, _ := v.(json.String)
		return s
	} else when intrinsics.type_is_slice(T) {
		items, _ := v.(json.Array)
		out := make(T, len(items))
		for item, i in items {
			out[i] = whlah_decode(item, intrinsics.type_elem_type(T))
		}
		return out
	} else when intrinsics.type_is_pointer(T) {
		N :: intrinsics.type_elem_type(T)
		items, _ := v.(json.Array)
		when intrinsics.type_has_field(N, "next") {
			return whlah_list_from(items, N)
		} else {
			return whlah_tree_from(items, N)
		}
	} else {
		#panic("whlah: unsupported type")
	}
}

// The text with U+FFFD in place of bytes that are not valid UTF-8, which the marshaller
// would write as an escape no JSON reader accepts, and which is never an expected output.
whlah_valid_text :: proc(x: string) -> string {
	if utf8.valid_string(x) {
		return x
	}
	fixed := strings.builder_make()
	for r in x {
		strings.write_rune(&fixed, r)
	}
	return strings.to_string(fixed)
}

// Converts an Odin value to JSON, the inverse of `whlah_decode`.
whlah_encode :: proc(x: $T) -> json.Value {
	when T == int {
		return json.Integer(x)
	} else when T == f64 {
		// Not valid JSON: named in a string, which no float expected output equals.
		switch {
		case x != x:
			return json.String("NaN")
		case x > max(f64):
			return json.String("Infinity")
		case x < -max(f64):
			return json.String("-Infinity")
		}
		return json.Float(x)
	} else when T == bool {
		return json.Boolean(x)
	} else when T == string {
		return json.String(whlah_valid_text(x))
	} else when intrinsics.type_is_slice(T) {
		out := make(json.Array, len(x))
		for item, i in x {
			out[i] = whlah_encode(item)
		}
		return out
	} else when intrinsics.type_is_pointer(T) {
		when intrinsics.type_has_field(intrinsics.type_elem_type(T), "next") {
			return whlah_list_to(x)
		} else {
			return whlah_tree_to(x)
		}
	} else {
		#panic("whlah: unsupported type")
	}
}

whlah_list_from :: proc(items: json.Array, $N: typeid) -> ^N {
	head: ^N
	tail: ^N
	for item in items {
		node := new(N)
		node.val = whlah_to_int(item)
		if tail == nil {
			head = node
		} else {
			tail.next = node
		}
		tail = node
	}
	return head
}

whlah_list_to :: proc(head: ^$N) -> json.Value {
	out := make(json.Array, 0, 16)
	for node := head; node != nil; node = node.next {
		append(&out, json.Integer(node.val))
	}
	return out
}

whlah_tree_from :: proc(items: json.Array, $N: typeid) -> ^N {
	if len(items) == 0 {
		return nil
	}
	root := new(N)
	root.val = whlah_to_int(items[0])
	queue := make([dynamic]^N)
	append(&queue, root)
	next := 1
	for head := 0; head < len(queue) && next < len(items); head += 1 {
		node := queue[head]
		for side in 0 ..< 2 {
			if next >= len(items) {
				break
			}
			item := items[next]
			next += 1
			if _, is_null := item.(json.Null); is_null {
				continue
			}
			child := new(N)
			child.val = whlah_to_int(item)
			append(&queue, child)
			if side == 0 {
				node.left = child
			} else {
				node.right = child
			}
		}
	}
	return root
}

whlah_tree_to :: proc(root: ^$N) -> json.Value {
	out := make(json.Array, 0, 16)
	if root == nil {
		return out
	}
	queue := make([dynamic]^N)
	append(&queue, root)
	for head := 0; head < len(queue); head += 1 {
		node := queue[head]
		if node == nil {
			append(&out, json.Null{})
			continue
		}
		append(&out, json.Integer(node.val))
		append(&queue, node.left)
		append(&queue, node.right)
	}
	for len(out) > 0 {
		if _, is_null := out[len(out) - 1].(json.Null); !is_null {
			break
		}
		pop(&out)
	}
	return out
}
