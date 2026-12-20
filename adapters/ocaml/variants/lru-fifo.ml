(* Not refreshed on a read: the cache evicts first in, first out. *)
type lru_cache = { capacity : int; values : (int, int) Hashtbl.t; order : int Queue.t }

let create (capacity : int) : lru_cache =
  { capacity; values = Hashtbl.create capacity; order = Queue.create () }

let get (self : lru_cache) (key : int) : int =
  match Hashtbl.find_opt self.values key with Some v -> v | None -> -1

let put (self : lru_cache) (key : int) (value : int) : unit =
  if not (Hashtbl.mem self.values key) then begin
    Queue.add key self.order;
    if Queue.length self.order > self.capacity then Hashtbl.remove self.values (Queue.pop self.order)
  end;
  Hashtbl.replace self.values key value
