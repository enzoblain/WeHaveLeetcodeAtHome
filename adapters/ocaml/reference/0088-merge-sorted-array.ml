let merge (nums1 : int array) (m : int) (nums2 : int array) (n : int) : unit =
  let i = ref m and j = ref n in
  for k = m + n - 1 downto 0 do
    if !j = 0 || (!i > 0 && nums1.(!i - 1) > nums2.(!j - 1)) then begin
      decr i;
      nums1.(k) <- nums1.(!i)
    end
    else begin
      decr j;
      nums1.(k) <- nums2.(!j)
    end
  done
