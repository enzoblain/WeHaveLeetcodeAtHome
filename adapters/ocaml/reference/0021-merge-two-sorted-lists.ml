let merge_two_lists (list1 : list_node) (list2 : list_node) : list_node =
  (* Iterative, so long lists do not need a deep stack. *)
  let head = Cons { value = 0; next = Nil } in
  let tail = ref head in
  let append node =
    (match !tail with Cons t -> t.next <- node | Nil -> ());
    tail := node
  in
  let rec go a b =
    match (a, b) with
    | Nil, rest | rest, Nil -> append rest
    | Cons x, Cons y ->
      if x.value <= y.value then (append a; go x.next b) else (append b; go a y.next)
  in
  go list1 list2;
  match head with Cons h -> h.next | Nil -> Nil
