module Solution where

-- In place in the other languages: here the new value of nums1 is returned.
merge :: [Int] -> Int -> [Int] -> Int -> [Int]
merge nums1 m nums2 n = go (take m nums1) (take n nums2)
  where
    go [] ys = ys
    go xs [] = xs
    go (x : xs) (y : ys)
      | x <= y = x : go xs (y : ys)
      | otherwise = y : go (x : xs) ys
