package solution

// Runtime of the whlah harness: converts the JSON values of the normalized
// tests to Odin values and back. The generated `main` (see `cli/src/odin.rs`)
// uses it; it never names `ListNode` or `TreeNode`, so it compiles whether or
// not the answer file defines them.

import "base:intrinsics"
import "base:runtime"
import "core:bufio"
import "core:c"
import "core:encoding/json"
import "core:fmt"
import "core:mem"
import "core:mem/tlsf"
import "core:os"
import "core:slice"
@(require) import "core:strconv"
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

// The tests file, read one test at a time so that only the running one is in
// memory: the CLI writes `{"tests":[`, each test on a line of its own (all but
// the last end with a comma), then `]}`.
Whlah_Tests :: struct {
	reader: bufio.Reader,
	// The running test, in the default heap: freed when the next one is read.
	test:   json.Value,
	// In kilobytes: the resident memory of the process before any loading, the one
	// and its peak once the inputs of the running test were ready, and the peak of
	// the answer (0 where it is unknown).
	start_kb, loaded_kb, loaded_peak_kb, answer_kb: int,
}

whlah_tests: ^Whlah_Tests

// Keeps the original standard output for the results and points file
// descriptor 1 at stderr, then opens the tests file given as the first
// argument. Stops the harness when it cannot.
whlah_load :: proc() {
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
	file, open_err := os.open(os.args[1])
	if open_err != nil {
		fmt.eprintfln("cannot read %s", os.args[1])
		whlah_fail()
	}
	whlah_tests = new(Whlah_Tests)
	whlah_tests.start_kb, _ = whlah_resident_kb()
	bufio.reader_init(&whlah_tests.reader, os.to_reader(file), 1 << 16)
	header := whlah_line()
	defer delete(header)
	if string(header) != "{\"tests\":[\n" {
		fmt.eprintfln("%s does not start with `tests`", os.args[1])
		whlah_fail()
	}
}

// The next line of the tests file, in the default heap.
whlah_line :: proc() -> []byte {
	line, err := bufio.reader_read_bytes(&whlah_tests.reader, '\n', runtime.heap_allocator())
	if err != nil && len(line) == 0 {
		fmt.eprintln("the tests file is cut")
		whlah_fail()
	}
	return line
}

// Frees the test before, then reads the next one; false after the last.
whlah_next :: proc() -> (test: json.Value, more: bool) {
	context.allocator = runtime.heap_allocator()
	json.destroy_value(whlah_tests.test)
	whlah_tests.test = nil
	line := whlah_line()
	defer delete(line)
	text := strings.trim_suffix(string(line), "\n")
	if text == "]}" {
		return nil, false
	}
	err: json.Error
	whlah_tests.test, err = json.parse(transmute([]byte)strings.trim_suffix(text, ","), parse_integers = true)
	if err != nil {
		fmt.eprintfln("invalid JSON in %s: %v", os.args[1], err)
		whlah_fail()
	}
	return whlah_tests.test, true
}

// Tells the CLI that the inputs of the test are ready: its clock starts here, so
// reading them is never part of the answer's time. The peak of the process is
// reset (Linux only) and what it holds noted, so that loading is not part of the
// answer's memory either.
whlah_loaded :: proc() {
	if fd, err := os.open("/proc/self/clear_refs", {.Write}); err == nil {
		os.write_string(fd, "5")
		os.close(fd)
	}
	whlah_tests.loaded_kb, whlah_tests.loaded_peak_kb = whlah_resident_kb()
	whlah_write(transmute([]byte)string("whlah-loaded\n"))
}

// The time since `start`, when the answer was called; also notes the memory it
// took: the peak of the process less what loading had added to it. A peak that
// did not move (macOS cannot reset it) is an older one, higher than anything this
// answer reached: the size of the process now stands in for it.
whlah_finished :: proc(start: time.Time) -> time.Duration {
	elapsed := time.since(start)
	resident, peak := whlah_resident_kb()
	high := peak if peak > whlah_tests.loaded_peak_kb else resident
	loading := max(whlah_tests.loaded_kb - whlah_tests.start_kb, 0)
	whlah_tests.answer_kb = max(high - loading, 1) if resident > 0 else 0
	return elapsed
}

// Address space reserved for the memory of one test. Pages cost nothing until
// touched, so this is no memory use; a test needing more than this is far over
// any memory limit anyway.
WHLAH_ARENA_BYTES :: 4 << 30

// The memory of one test: a TLSF heap over an anonymous mapping, this header at
// its start. Memory freed during the test is reused, as with the default heap
// (a bump arena never reuses it, so an answer that makes and deletes temporary
// slices in a loop would run out). After the test, the mapping is unmapped, the
// solution's leaks included, unless a global still reaches into it (see
// `whlah_end_test`).
Whlah_Arena :: struct {
	region: []byte,
	heap:   tlsf.Allocator,
	// End of the highest block ever handed out: nothing above it holds a pointer.
	top:    uintptr,
	marked: bool,
	// Kept after its test, its unused address space given back: it no longer allocates.
	kept:   bool,
}

// Where the harness's allocator finds the arenas. It lives in the default heap,
// which the root scan never reads: a global pointer to an arena would make the
// scan keep it.
Whlah_State :: struct {
	// The arena of the running test, nil between tests.
	current: ^Whlah_Arena,
	// The arenas of past tests that globals still reach, sorted by address.
	kept:    [dynamic]^Whlah_Arena,
}

whlah_state: ^Whlah_State

// Starts the memory accounting of one test: maps its arena (the caller makes
// `whlah_arena_allocator` the context allocator and calls `whlah_end_test`
// after the test).
whlah_begin_test :: proc() -> ^Whlah_Arena {
	if whlah_state == nil {
		whlah_state = new(Whlah_State, runtime.heap_allocator())
		whlah_state.kept.allocator = runtime.heap_allocator()
	}
	// A crash must stay quick: a core file would include the whole arena mapping.
	no_core := posix.rlimit{0, 0}
	posix.setrlimit(.CORE, &no_core)
	header := mem.align_forward_int(size_of(Whlah_Arena), 64)
	for size := WHLAH_ARENA_BYTES; size >= 1 << 20; size /= 2 {
		base := posix.mmap(nil, uint(size), {.READ, .WRITE}, {.ANONYMOUS, .PRIVATE})
		if base == posix.MAP_FAILED {
			continue
		}
		whlah_small_pages(base, uint(size))
		region := ([^]byte)(base)[:size]
		a := (^Whlah_Arena)(base)
		a.region = region
		if tlsf.init_from_buffer(&a.heap, region[header:]) == .None {
			a.top = uintptr(base) + uintptr(header)
			whlah_state.current = a
			return a
		}
		posix.munmap(base, uint(size))
	}
	fmt.eprintln("cannot allocate the memory of the test")
	whlah_fail()
}

// The allocator of the tests. Every allocator a test hands out is this one,
// whatever arena was current then: a global `[dynamic]` or `map` filled in an
// earlier test keeps it, and its new blocks still go to the running test.
whlah_arena_allocator :: proc(a: ^Whlah_Arena) -> mem.Allocator {
	return {procedure = whlah_arena_proc, data = nil}
}

// Allocates in the arena of the running test (in the default heap between
// tests, for a thread the answer left running), and frees or resizes a block in
// the arena that holds it: a kept arena never grows, so its unused address
// space can be given back (see `whlah_keep`).
whlah_arena_proc :: proc(
	data: rawptr,
	mode: mem.Allocator_Mode,
	size, alignment: int,
	old_memory: rawptr,
	old_size: int,
	loc := #caller_location,
) -> (
	[]byte,
	mem.Allocator_Error,
) {
	current := whlah_state.current
	switch mode {
	case .Alloc, .Alloc_Non_Zeroed:
		return whlah_alloc_in(current, mode, size, alignment, loc)
	case .Free:
		if old_memory == nil {
			return nil, .None
		}
		return whlah_proc_in(whlah_owner(old_memory), .Free, 0, 0, old_memory, old_size, loc)
	case .Resize, .Resize_Non_Zeroed:
		alloc_mode: mem.Allocator_Mode = .Alloc if mode == .Resize else .Alloc_Non_Zeroed
		if old_memory == nil {
			return whlah_alloc_in(current, alloc_mode, size, alignment, loc)
		}
		owner := whlah_owner(old_memory)
		if owner == current {
			return whlah_alloc_in(current, mode, size, alignment, loc, old_memory, old_size)
		}
		// The block is in a kept arena or the default heap: it moves to the running test.
		moved: []byte
		if size > 0 {
			err: mem.Allocator_Error
			moved, err = whlah_alloc_in(current, alloc_mode, size, alignment, loc)
			if err != .None {
				return nil, err
			}
			mem.copy(raw_data(moved), old_memory, min(old_size, size))
		}
		whlah_proc_in(owner, .Free, 0, 0, old_memory, old_size, loc)
		return moved, .None
	case .Free_All, .Query_Features, .Query_Info:
		return whlah_proc_in(current, mode, size, alignment, old_memory, old_size, loc)
	}
	return nil, .Mode_Not_Implemented
}

// Calls the allocator of arena `a` (the default heap when nil) and records how
// high its blocks go.
whlah_alloc_in :: proc(
	a: ^Whlah_Arena,
	mode: mem.Allocator_Mode,
	size, alignment: int,
	loc: runtime.Source_Code_Location,
	old_memory: rawptr = nil,
	old_size := 0,
) -> (
	[]byte,
	mem.Allocator_Error,
) {
	bytes, err := whlah_proc_in(a, mode, size, alignment, old_memory, old_size, loc)
	if a != nil && err == .None && len(bytes) > 0 {
		a.top = max(a.top, uintptr(raw_data(bytes)) + uintptr(len(bytes)))
	}
	return bytes, err
}

whlah_proc_in :: proc(
	a: ^Whlah_Arena,
	mode: mem.Allocator_Mode,
	size, alignment: int,
	old_memory: rawptr,
	old_size: int,
	loc: runtime.Source_Code_Location,
) -> (
	[]byte,
	mem.Allocator_Error,
) {
	if a == nil {
		heap := runtime.heap_allocator()
		return heap.procedure(heap.data, mode, size, alignment, old_memory, old_size, loc)
	}
	return tlsf.allocator_proc(&a.heap, mode, size, alignment, old_memory, old_size, loc)
}

// The arena holding `p`: the running one, a kept one, or nil for the default heap.
whlah_owner :: proc(p: rawptr) -> ^Whlah_Arena {
	address := uintptr(p)
	if c := whlah_state.current; c != nil && address >= uintptr(c) && address < c.top {
		return c
	}
	kept := whlah_state.kept[:]
	i, j := 0, len(kept)
	for i < j {
		m := (i + j) / 2
		if uintptr(kept[m]) <= address {
			i = m + 1
		} else {
			j = m
		}
	}
	if i > 0 && address < kept[i - 1].top {
		return kept[i - 1]
	}
	return nil
}

// Ends a test: keeps the arenas a global can still reach, directly or through
// another kept arena, and unmaps the others, so memory leaked in a test does
// not count in the next while what a global holds (a memo table, a cache)
// stays valid. The reach is found as a conservative collector would: every
// aligned word of the program's globals and of the reached arenas that falls
// inside an arena reaches it. While a thread the answer started is still
// running, every arena is kept: its stack may point anywhere.
whlah_end_test :: proc(current: ^Whlah_Arena) {
	context.allocator = runtime.heap_allocator()
	state := whlah_state
	state.current = nil
	arenas := make([dynamic]^Whlah_Arena, 0, len(state.kept) + 1)
	defer delete(arenas)
	append(&arenas, ..state.kept[:])
	append(&arenas, current)
	slice.sort_by(arenas[:], proc(x, y: ^Whlah_Arena) -> bool {
		return uintptr(x) < uintptr(y)
	})
	for a in arenas {
		a.marked = false
	}
	if whlah_threads() > 1 {
		for a in arenas {
			a.marked = true
		}
	} else {
		start, end := whlah_globals()
		whlah_mark(start, end, arenas[:])
		// Each pass scans the arenas reached so far; it stops when one reaches no new arena.
		scanned := make([]bool, len(arenas))
		defer delete(scanned)
		for changed := true; changed; {
			changed = false
			for a, i in arenas {
				if a.marked && !scanned[i] {
					scanned[i] = true
					changed = true
					whlah_mark_resident(a, arenas[:])
				}
			}
		}
	}
	clear(&state.kept)
	for a in arenas {
		if a.marked {
			whlah_keep(a)
			append(&state.kept, a)
		} else {
			posix.munmap(raw_data(a.region), uint(len(a.region)))
		}
	}
}

// Gives back the address space of a kept arena between its highest block and
// the end marker of its heap, in its last pages: each arena reserves 4 GB, and
// a limit on the address space (`--local` on Linux) would otherwise stop the
// tests after a few kept ones. A kept arena allocates no more (see
// `whlah_arena_proc`); freeing one of its blocks only writes next to its blocks
// and in the end marker, both still mapped.
whlah_keep :: proc(a: ^Whlah_Arena) {
	if a.kept {
		return
	}
	a.kept = true
	page := uintptr(posix.sysconf(._PAGESIZE))
	start := raw_data(a.region)
	// The free block after the highest one starts with a header just above it.
	used := mem.align_forward_uintptr(a.top + 64, page)
	tail := uintptr(start) + uintptr(len(a.region)) - 2 * page
	if used < tail {
		posix.munmap(rawptr(used), uint(tail - used))
	}
}

// Marks the arenas that an aligned word of `[start, end)` points into; `arenas`
// is sorted by address.
whlah_mark :: proc(start, end: uintptr, arenas: []^Whlah_Arena) {
	lo := uintptr(arenas[0])
	last := arenas[len(arenas) - 1]
	hi := uintptr(last) + uintptr(len(last.region))
	for p := mem.align_forward_uintptr(start, size_of(uintptr)); p + size_of(uintptr) <= end; p += size_of(uintptr) {
		word := (^uintptr)(p)^
		if word < lo || word >= hi {
			continue
		}
		// The last arena starting at or below `word`.
		i, j := 0, len(arenas)
		for j - i > 1 {
			m := (i + j) / 2
			if uintptr(arenas[m]) <= word {
				i = m
			} else {
				j = m
			}
		}
		a := arenas[i]
		if word < uintptr(a) + uintptr(len(a.region)) {
			a.marked = true
		}
	}
}

// Marks what the resident pages of `a` below its highest block point into: a
// page never touched holds no pointer, and reading it would make it resident.
whlah_mark_resident :: proc(a: ^Whlah_Arena, arenas: []^Whlah_Arena) {
	page := uintptr(posix.sysconf(._PAGESIZE))
	start := uintptr(raw_data(a.region))
	pages := int((a.top - start + page - 1) / page)
	resident := make([]u8, pages)
	defer delete(resident)
	if whlah_mincore(rawptr(start), uint(pages) * uint(page), raw_data(resident)) != 0 {
		// Without the map of resident pages, everything below the top is read.
		whlah_mark(start, a.top, arenas)
		return
	}
	for r, i in resident {
		if r & 1 != 0 {
			first := start + uintptr(i) * page
			whlah_mark(first, min(first + page, a.top), arenas)
		}
	}
}

when ODIN_OS == .Darwin {
	foreign import whlah_libc "system:System"

	@(private = "file")
	Whlah_Task_Info :: struct {
		sizes:   [6]u64,
		counts:  [9]i32,
		threads: i32,
		rest:    [2]i32,
	}

	foreign whlah_libc {
		@(link_name = "_mh_execute_header")
		whlah_mach_header: u8
		@(link_name = "getsegmentdata")
		whlah_segment_data :: proc(header: rawptr, name: cstring, size: ^c.ulong) -> [^]u8 ---
		@(link_name = "proc_pidinfo")
		whlah_proc_pidinfo :: proc(pid: posix.pid_t, flavor: c.int, arg: u64, buffer: rawptr, size: c.int) -> c.int ---
		@(link_name = "mincore")
		whlah_mincore :: proc(addr: rawptr, length: uint, vec: [^]u8) -> c.int ---
		@(link_name = "getrusage")
		whlah_getrusage :: proc(who: c.int, usage: ^[18]i64) -> c.int ---
	}

	whlah_small_pages :: proc(base: rawptr, size: uint) {}

	// Resident memory of the process and its peak so far, in kilobytes.
	whlah_resident_kb :: proc() -> (resident, peak: int) {
		info: Whlah_Task_Info
		// PROC_PIDTASKINFO, whose second size is the resident one.
		if whlah_proc_pidinfo(posix.getpid(), 4, 0, &info, size_of(info)) != size_of(info) {
			return 0, 0
		}
		// `struct rusage`: two `timeval`s, then `ru_maxrss`, in bytes on macOS.
		usage: [18]i64
		whlah_getrusage(0, &usage)
		return int(info.sizes[1] / 1024), int(usage[4] / 1024)
	}

	// Bounds of the program's global variables: its `__DATA` segment.
	whlah_globals :: proc() -> (uintptr, uintptr) {
		size: c.ulong
		start := whlah_segment_data(&whlah_mach_header, "__DATA", &size)
		return uintptr(start), uintptr(start) + uintptr(size)
	}

	// Number of threads of the process.
	whlah_threads :: proc() -> int {
		info: Whlah_Task_Info
		// PROC_PIDTASKINFO
		if whlah_proc_pidinfo(posix.getpid(), 4, 0, &info, size_of(info)) != size_of(info) {
			return 1
		}
		return int(info.threads)
	}
} else {
	foreign import whlah_libc "system:c"

	foreign whlah_libc {
		// Set by the C start files and the linker around `.data` and `.bss`.
		@(link_name = "__data_start")
		whlah_data_start: u8
		@(link_name = "_end")
		whlah_data_end: u8
		@(link_name = "mincore")
		whlah_mincore :: proc(addr: rawptr, length: uint, vec: [^]u8) -> c.int ---
		@(link_name = "madvise")
		whlah_madvise :: proc(addr: rawptr, length: uint, advice: c.int) -> c.int ---
	}

	// Asks for 4 KB pages at both ends of an arena, where the heap's header,
	// its end marker and the small blocks of a test lie: with transparent huge
	// pages, the few bytes a test leaves in a kept arena would hold two 2 MB
	// pages resident. Large blocks, further in, keep the faster huge pages.
	whlah_small_pages :: proc(base: rawptr, size: uint) {
		MADV_NOHUGEPAGE :: 15
		ends :: 2 << 20
		if size <= 2 * ends {
			whlah_madvise(base, size, MADV_NOHUGEPAGE)
			return
		}
		whlah_madvise(base, ends, MADV_NOHUGEPAGE)
		whlah_madvise(rawptr(uintptr(base) + uintptr(size - ends)), ends, MADV_NOHUGEPAGE)
	}

	// Bounds of the program's global variables: `.data` and `.bss`.
	whlah_globals :: proc() -> (uintptr, uintptr) {
		return uintptr(&whlah_data_start), uintptr(&whlah_data_end)
	}

	// Resident memory of the process and its peak since the last reset, in kilobytes.
	whlah_resident_kb :: proc() -> (resident, peak: int) {
		return whlah_status("VmRSS:", 0), whlah_status("VmHWM:", 0)
	}

	// Number of threads of the process.
	whlah_threads :: proc() -> int {
		return whlah_status("Threads:", 1)
	}

	// The number after `key` in `/proc/self/status`, or `missing` without it.
	whlah_status :: proc(key: string, missing: int) -> int {
		data, err := os.read_entire_file("/proc/self/status", context.allocator)
		if err != nil {
			return missing
		}
		defer delete(data)
		text := string(data)
		for line in strings.split_lines_iterator(&text) {
			if strings.has_prefix(line, key) {
				n, _ := strconv.parse_int(strings.trim_space(strings.trim_suffix(line[len(key):], "kB")))
				return n
			}
		}
		return missing
	}
}

// Writes the result of test `index` as one JSON line on `whlah_results`: `{"test":0,"output":...,"ns":123,"kb":4096}`;
// `kb` is left out where the peak memory is unknown.
whlah_emit :: proc(index: int, output: json.Value, elapsed: time.Duration) {
	line := make(json.Object)
	line["test"] = json.Integer(index)
	line["output"] = output
	line["ns"] = json.Integer(time.duration_nanoseconds(elapsed))
	if whlah_tests.answer_kb > 0 {
		line["kb"] = json.Integer(whlah_tests.answer_kb)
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
		// A copy in the memory of the test: the JSON goes with the next test, while a
		// global of the answer may keep the text.
		s, _ := v.(json.String)
		return strings.clone(s)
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
