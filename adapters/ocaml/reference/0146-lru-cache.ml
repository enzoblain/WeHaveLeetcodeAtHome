(* A doubly-linked list of entries, most recently used first, and a table from
   keys to their entries. *)
type entry = {
  key : int;
  mutable value : int;
  mutable prev : entry option;
  mutable next : entry option;
}

type lru_cache = {
  capacity : int;
  table : (int, entry) Hashtbl.t;
  mutable first : entry option;
  mutable last : entry option;
}

let create (capacity : int) : lru_cache =
  { capacity; table = Hashtbl.create capacity; first = None; last = None }

let unlink cache e =
  (match e.prev with Some p -> p.next <- e.next | None -> cache.first <- e.next);
  (match e.next with Some n -> n.prev <- e.prev | None -> cache.last <- e.prev);
  e.prev <- None;
  e.next <- None

let push_front cache e =
  e.next <- cache.first;
  (match cache.first with Some f -> f.prev <- Some e | None -> cache.last <- Some e);
  cache.first <- Some e

let get (self : lru_cache) (key : int) : int =
  match Hashtbl.find_opt self.table key with
  | None -> -1
  | Some e ->
    unlink self e;
    push_front self e;
    e.value

let put (self : lru_cache) (key : int) (value : int) : unit =
  match Hashtbl.find_opt self.table key with
  | Some e ->
    e.value <- value;
    unlink self e;
    push_front self e
  | None ->
    let e = { key; value; prev = None; next = None } in
    Hashtbl.replace self.table key e;
    push_front self e;
    if Hashtbl.length self.table > self.capacity then
      match self.last with
      | Some old ->
        unlink self old;
        Hashtbl.remove self.table old.key
      | None -> ()
