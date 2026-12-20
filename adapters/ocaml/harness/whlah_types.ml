(* Node types of the OCaml harness for `whlah test`. The answer is compiled with
   `-open Whlah_types`, so it names them without a prefix, as the starter shows. *)

(** A singly-linked list: [Nil] is the empty list. *)
type list_node = Nil | Cons of { mutable value : int; mutable next : list_node }

(** A binary tree: [Leaf] is the empty tree. *)
type tree = Leaf | Node of { mutable value : int; mutable left : tree; mutable right : tree }
