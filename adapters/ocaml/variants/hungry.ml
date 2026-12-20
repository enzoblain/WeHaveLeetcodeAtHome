let two_sum (nums : int array) (target : int) : int array =
  (* Fills 2 GiB, far over the 256 MB limit. *)
  let hog = Array.make (1 lsl 28) 1 in
  [| hog.(Array.length hog / 2); 0 |]
