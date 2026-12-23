(* Static part of the OCaml harness for `whlah test`; the CLI writes it next to the
   answer and a generated `whlah_main.ml` that reads each test and calls the
   answer. Only the standard library and `unix` (shipped with the compiler) are
   used: nothing is downloaded to build an answer. *)

open Whlah_types

(** A tests file the harness cannot read: exit status 111, the CLI's own error. *)
exception Bad_test of string

let bad message = raise (Bad_test message)

(* JSON: a small reader for the tests file. Numbers keep their text, so integers
   are read exactly. *)

type json =
  | Null
  | Bool of bool
  | Num of string
  | Str of string
  | Arr of json array
  | Obj of (string * json) list

let parse (s : string) : json =
  let at = ref 0 in
  let n = String.length s in
  let fail what = bad (Printf.sprintf "invalid JSON at byte %d: %s" !at what) in
  let rec skip () =
    if !at < n && (s.[!at] = ' ' || s.[!at] = '\n' || s.[!at] = '\r' || s.[!at] = '\t')
    then (incr at; skip ())
  in
  let expect word value =
    let l = String.length word in
    if !at + l <= n && String.sub s !at l = word then (at := !at + l; value)
    else fail ("expected " ^ word)
  in
  let hex4 () =
    if !at + 4 > n then fail "short \\u escape";
    match int_of_string_opt ("0x" ^ String.sub s !at 4) with
    | Some v -> at := !at + 4; v
    | None -> fail "bad \\u escape"
  in
  let string () =
    incr at;
    let b = Buffer.create 16 in
    let rec go () =
      if !at >= n then fail "unterminated string";
      let c = s.[!at] in
      incr at;
      match c with
      | '"' -> Buffer.contents b
      | '\\' ->
        if !at >= n then fail "unterminated string";
        let e = s.[!at] in
        incr at;
        (match e with
         | '"' | '\\' | '/' -> Buffer.add_char b e
         | 'b' -> Buffer.add_char b '\b'
         | 'f' -> Buffer.add_char b '\012'
         | 'n' -> Buffer.add_char b '\n'
         | 'r' -> Buffer.add_char b '\r'
         | 't' -> Buffer.add_char b '\t'
         | 'u' ->
           let code = hex4 () in
           let code =
             if code >= 0xD800 && code < 0xDC00 && !at + 1 < n && s.[!at] = '\\' && s.[!at + 1] = 'u'
             then (at := !at + 2; 0x10000 + ((code - 0xD800) lsl 10) + ((hex4 () - 0xDC00) land 0x3FF))
             else code
           in
           let u = if Uchar.is_valid code then Uchar.of_int code else Uchar.rep in
           Buffer.add_utf_8_uchar b u
         | _ -> fail "bad escape");
        go ()
      | c -> Buffer.add_char b c; go ()
    in
    go ()
  in
  let number () =
    let start = !at in
    while !at < n && (match s.[!at] with '0' .. '9' | '-' | '+' | '.' | 'e' | 'E' -> true | _ -> false) do
      incr at
    done;
    if !at = start then fail "unexpected character";
    Num (String.sub s start (!at - start))
  in
  (* Arrays and objects nest only as deep as the tests do: recursion is fine. *)
  let rec value () =
    skip ();
    if !at >= n then fail "unexpected end";
    match s.[!at] with
    | '{' ->
      incr at;
      skip ();
      if !at < n && s.[!at] = '}' then (incr at; Obj [])
      else
        let rec fields acc =
          skip ();
          if !at >= n || s.[!at] <> '"' then fail "expected a key";
          let k = string () in
          skip ();
          if !at >= n || s.[!at] <> ':' then fail "expected `:`";
          incr at;
          let v = value () in
          skip ();
          if !at < n && s.[!at] = ',' then (incr at; fields ((k, v) :: acc))
          else if !at < n && s.[!at] = '}' then (incr at; Obj (List.rev ((k, v) :: acc)))
          else fail "expected `,` or `}`"
        in
        fields []
    | '[' ->
      incr at;
      skip ();
      if !at < n && s.[!at] = ']' then (incr at; Arr [||])
      else
        let rec items acc =
          let v = value () in
          skip ();
          if !at < n && s.[!at] = ',' then (incr at; items (v :: acc))
          else if !at < n && s.[!at] = ']' then (incr at; Arr (Array.of_list (List.rev (v :: acc))))
          else fail "expected `,` or `]`"
        in
        items []
    | '"' -> Str (string ())
    | 't' -> expect "true" (Bool true)
    | 'f' -> expect "false" (Bool false)
    | 'n' -> expect "null" Null
    | _ -> number ()
  in
  let v = value () in
  skip ();
  if !at <> n then fail "trailing characters";
  v

let get (j : json) (key : string) : json option =
  match j with Obj fields -> List.assoc_opt key fields | _ -> None

let expected what (j : json) =
  let kind =
    match j with
    | Null -> "null" | Bool _ -> "a boolean" | Num _ -> "a number"
    | Str _ -> "a string" | Arr _ -> "an array" | Obj _ -> "an object"
  in
  bad (Printf.sprintf "expected %s, got %s" what kind)

(* Values of the answer's types made from their JSON form in the tests. *)

let int_of (j : json) : int =
  match j with
  | Num t -> (match int_of_string_opt t with Some v -> v | None -> expected "an integer that fits in `int`" j)
  | _ -> expected "an integer" j

let float_of (j : json) : float =
  match j with
  | Num t -> (match float_of_string_opt t with Some v -> v | None -> expected "a number" j)
  | _ -> expected "a number" j

let bool_of (j : json) : bool = match j with Bool b -> b | _ -> expected "a boolean" j
let string_of (j : json) : string = match j with Str s -> s | _ -> expected "a string" j

let array_of (item : json -> 'a) (j : json) : 'a array =
  match j with Arr items -> Array.map item items | _ -> expected "an array" j

(* Built from the end, without recursion: lists can be long. *)
let list_node_of (j : json) : list_node =
  let values = array_of int_of j in
  let head = ref Nil in
  for i = Array.length values - 1 downto 0 do
    head := Cons { value = values.(i); next = !head }
  done;
  !head

(** A tree from its level-order array, [null] marking missing children. *)
let tree_of (j : json) : tree =
  let items = match j with Arr items -> items | _ -> expected "an array" j in
  let node item = match item with Null -> Leaf | v -> Node { value = int_of v; left = Leaf; right = Leaf } in
  if Array.length items = 0 then Leaf
  else begin
    let root = node items.(0) in
    let parents = Queue.create () in
    if root <> Leaf then Queue.add root parents;
    let i = ref 1 in
    while !i < Array.length items && not (Queue.is_empty parents) do
      (match Queue.pop parents with
       | Node p ->
         let left = node items.(!i) in
         p.left <- left;
         if left <> Leaf then Queue.add left parents;
         incr i;
         if !i < Array.length items then begin
           let right = node items.(!i) in
           p.right <- right;
           if right <> Leaf then Queue.add right parents
         end;
         incr i
       | Leaf -> ())
    done;
    root
  end

(* Values of the answer's types written as JSON. *)

let write_null (b : Buffer.t) () = Buffer.add_string b "null"
let write_int (b : Buffer.t) (v : int) = Buffer.add_string b (string_of_int v)

let write_float (b : Buffer.t) (v : float) =
  if Float.is_finite v then Buffer.add_string b (Printf.sprintf "%.17g" v)
  else
    (* Not valid JSON: named in a string, which no float expected output equals. *)
    Buffer.add_string b
      (if Float.is_nan v then "\"NaN\"" else if v > 0. then "\"Infinity\"" else "\"-Infinity\"")

let write_bool (b : Buffer.t) (v : bool) = Buffer.add_string b (if v then "true" else "false")

let write_string (b : Buffer.t) (v : string) =
  Buffer.add_char b '"';
  String.iter
    (fun c ->
      match c with
      | '"' -> Buffer.add_string b "\\\""
      | '\\' -> Buffer.add_string b "\\\\"
      | '\n' -> Buffer.add_string b "\\n"
      | '\r' -> Buffer.add_string b "\\r"
      | '\t' -> Buffer.add_string b "\\t"
      | c when Char.code c < 0x20 -> Buffer.add_string b (Printf.sprintf "\\u%04x" (Char.code c))
      | c -> Buffer.add_char b c)
    v;
  Buffer.add_char b '"'

let write_array (item : Buffer.t -> 'a -> unit) (b : Buffer.t) (v : 'a array) =
  Buffer.add_char b '[';
  Array.iteri (fun i x -> if i > 0 then Buffer.add_char b ','; item b x) v;
  Buffer.add_char b ']'

(** Above this many nodes a returned list or tree is taken for a cycle. *)
let max_nodes = 50_000_000

(** A list as an array; an empty list is [[]], as in the tests. *)
let write_list_node (b : Buffer.t) (head : list_node) =
  Buffer.add_char b '[';
  let rec go count node =
    match node with
    | Nil -> ()
    | Cons { value; next } ->
      if count > max_nodes then failwith "the returned list does not end (a cycle?)";
      if count > 0 then Buffer.add_char b ',';
      write_int b value;
      go (count + 1) next
  in
  go 0 head;
  Buffer.add_char b ']'

(** Level order with [null] gaps, trailing ones cut; an empty tree is [[]]. *)
let write_tree (b : Buffer.t) (root : tree) =
  let items = ref [] in
  let count = ref 0 in
  let level = ref [ root ] in
  let continue = ref true in
  while !continue do
    let following = ref [] in
    let any = ref false in
    List.iter
      (fun node ->
        items := node :: !items;
        incr count;
        match node with
        | Node { left; right; _ } ->
          following := right :: left :: !following;
          if left <> Leaf || right <> Leaf then any := true
        | Leaf -> ())
      !level;
    if !count > max_nodes then failwith "the returned tree does not end (a cycle?)";
    if !any then level := List.rev !following else continue := false
  done;
  let rec trim = function Leaf :: rest -> trim rest | l -> l in
  let items = List.rev (trim !items) in
  Buffer.add_char b '[';
  List.iteri
    (fun i node ->
      if i > 0 then Buffer.add_char b ',';
      match node with Node { value; _ } -> write_int b value | Leaf -> Buffer.add_string b "null")
    items;
  Buffer.add_char b ']'

(** The argument [name] of a function test. *)
let arg (input : json) (name : string) (read : json -> 'a) : 'a =
  match get input name with
  | None -> bad (Printf.sprintf "the input has no `%s`" name)
  | Some v -> (try read v with Bad_test m -> bad (Printf.sprintf "`%s`: %s" name m))

(** Argument [index] of operation [op] of a design test. *)
let op_arg (args : json array) (index : int) (op : string) (read : json -> 'a) : 'a =
  try read args.(index) with Bad_test m -> bad (op ^ ": " ^ m)

(** Checks that operation [op] of a design test has [count] arguments. *)
let arity (args : json array) (count : int) (op : string) =
  if Array.length args <> count then
    bad (Printf.sprintf "%s takes %d arguments, got %d" op count (Array.length args))

(** The operations of a design test as [(name, arguments)], checked against the
    class name. *)
let operations (input : json) (cls : string) : (string * json array) array =
  match (get input "operations", get input "arguments") with
  | Some (Arr ops), Some (Arr args) ->
    if Array.length ops <> Array.length args || Array.length ops = 0 then
      bad "`operations` and `arguments` differ in length";
    Array.mapi
      (fun i op ->
        match (op, args.(i)) with
        | Str name, Arr a ->
          if (i = 0) <> (name = cls) then
            bad (Printf.sprintf "operation %d is `%s`: the class must be made first, and once" i name);
          (name, a)
        | _ -> bad (Printf.sprintf "operation %d is malformed" i))
      ops
  | _ -> bad "a design test needs `operations` and `arguments`"

(** The object of a design test, made by its first operation. *)
let the (obj : 'a option ref) : 'a = match !obj with Some o -> o | None -> assert false

(* Measure. *)

(** The result of one test: its output as JSON text, the time of the call and the
    peak of the memory it took. *)
type outcome = { text : string; ns : int; kb : int }

(* The largest major heap seen since the test began, in words: sampled at the end
   of every major cycle, and once more after the call. *)
let peak_words = ref 0

let sample () =
  let heap = (Gc.quick_stat ()).heap_words in
  if heap > !peak_words then peak_words := heap

let _alarm = Gc.create_alarm sample

(* Where the result lines go: a copy of the real standard output, set by [run]. *)
let results = ref stdout

(** Times [call] and measures the memory it takes, then writes its result with
    [write], outside the measure. The heap is compacted first, so the major heap
    holds only what is alive (the inputs, mostly). The memory taken is how far the
    major heap grew above that, plus the part of the minor heap the answer filled
    (at most its size): small allocations live there until they are collected.
    The inputs are ready here: a marker line tells the CLI, whose clock starts there,
    so reading them is never part of the answer's time. *)
let measure (call : unit -> 'a) (write : Buffer.t -> 'a -> unit) : outcome =
  Gc.compact ();
  Printf.fprintf !results "whlah-loaded\n%!";
  let before = Gc.quick_stat () in
  peak_words := before.heap_words;
  (* [Gc.minor_words] counts up to the allocation pointer; [quick_stat] only up to
     the last minor collection. *)
  let minor_before = Gc.minor_words () in
  let started = Unix.gettimeofday () in
  let result = call () in
  let ns = int_of_float ((Unix.gettimeofday () -. started) *. 1e9) in
  sample ();
  let grown = !peak_words - before.heap_words in
  let minor = int_of_float (Gc.minor_words () -. minor_before) in
  let words = max 0 grown + min minor (Gc.get ()).minor_heap_size in
  let bytes = words * (Sys.word_size / 8) in
  let b = Buffer.create 64 in
  write b result;
  (* Rounded up: a test that allocates anything shows at least 1 KB. *)
  { text = Buffer.contents b; ns; kb = (bytes + 1023) / 1024 }

let bad_tests message =
  prerr_string ("whlah harness: " ^ message ^ "\nwhlah-harness-failure\n");
  exit 111

(** The next test of the tests file, or [None] after the last one. It is read one test
    at a time so that only the running one is in memory: the CLI writes [{"tests":[],
    each test on a line of its own (all but the last end with a comma), then []}]. *)
let next_test (file : in_channel) : json option =
  match In_channel.input_line file with
  | None -> bad "the tests file is cut"
  | Some "]}" -> None
  | Some line ->
    let n = String.length line in
    Some (parse (if n > 0 && line.[n - 1] = ',' then String.sub line 0 (n - 1) else line))

(** Runs every test of the file named on the command line through [run_case],
    printing one JSON line per test ([{"test":0,"output":...,"ns":...,"kb":...}]). *)
let run (run_case : json -> outcome) =
  if Array.length Sys.argv <> 2 then bad_tests "usage: harness <tests.json>";
  let path = Sys.argv.(1) in
  let file = try open_in_bin path with Sys_error m -> bad_tests ("cannot read " ^ m) in
  if In_channel.input_line file <> Some "{\"tests\":[" then
    bad_tests (path ^ ": the tests file does not start with `tests`");
  (* The answer's printing goes to stderr so it never mixes with the results,
     which keep a copy of the real standard output. *)
  flush stdout;
  results := Unix.out_channel_of_descr (Unix.dup Unix.stdout);
  Unix.dup2 Unix.stderr Unix.stdout;
  let rec next i =
    let outcome =
      try
        match next_test file with
        | None -> None
        | Some test ->
          (match get test "input" with
           | None -> bad "it has no input"
           | Some input -> Some (run_case input))
      with
      | Bad_test m -> bad_tests (Printf.sprintf "test %d: %s" i m)
      | e ->
        flush stdout;
        prerr_string ("uncaught exception " ^ Printexc.to_string e ^ "\n");
        exit 1
    in
    match outcome with
    | None -> ()
    | Some { text; ns; kb } ->
      Printf.fprintf !results "{\"test\":%d,\"output\":%s,\"ns\":%d,\"kb\":%d}\n%!" i text ns kb;
      next (i + 1)
  in
  next 0;
  flush stdout;
  close_out !results
