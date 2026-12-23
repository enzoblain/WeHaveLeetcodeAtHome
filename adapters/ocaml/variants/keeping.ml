(* A design answer that returns its own array and tree, then changes them. *)
type keeper = { kept : int array; root : tree }

let create () : keeper =
  { kept = [| 1; 1 |]; root = Node { value = 1; left = Leaf; right = Leaf } }

let values (obj : keeper) : int array = obj.kept
let tree (obj : keeper) : tree = obj.root

let change (obj : keeper) (value : int) : unit =
  Array.fill obj.kept 0 2 value;
  match obj.root with Leaf -> () | Node n -> n.value <- value
