let two_sum (nums : int array) (target : int) : int array =
  let seen = Hashtbl.create (Array.length nums) in
  let answer = ref [||] in
  Array.iteri
    (fun i x ->
      if !answer = [||] then
        match Hashtbl.find_opt seen (target - x) with
        | Some j -> answer := [| j; i |]
        | None -> Hashtbl.replace seen x i)
    nums;
  !answer
