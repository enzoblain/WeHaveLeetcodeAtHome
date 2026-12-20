module Solution where

mergeTwoLists :: [Int] -> [Int] -> [Int]
mergeTwoLists [] ys = ys
mergeTwoLists xs [] = xs
mergeTwoLists (x : xs) (y : ys)
  | x <= y = x : mergeTwoLists xs (y : ys)
  | otherwise = y : mergeTwoLists (x : xs) ys
