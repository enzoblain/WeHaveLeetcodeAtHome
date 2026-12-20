let smallest_number (n : int) : string =
  if n = 1 then "1"
  else begin
    let n = ref n in
    let digits = Buffer.create 64 in
    for d = 9 downto 2 do
      while !n mod d = 0 do
        n := !n / d;
        Buffer.add_char digits (Char.chr (Char.code '0' + d))
      done
    done;
    if !n <> 1 then "-1"
    else String.init (Buffer.length digits) (fun i -> Buffer.nth digits (Buffer.length digits - 1 - i))
  end
