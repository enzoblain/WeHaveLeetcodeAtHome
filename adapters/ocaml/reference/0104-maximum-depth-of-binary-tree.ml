let rec max_depth (root : tree) : int =
  match root with
  | Leaf -> 0
  | Node { left; right; _ } -> 1 + max (max_depth left) (max_depth right)
