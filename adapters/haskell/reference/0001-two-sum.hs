module Solution where

import qualified Data.Map.Strict as M

twoSum :: [Int] -> Int -> [Int]
twoSum nums target = go M.empty (zip [0 ..] nums)
  where
    go _ [] = []
    go seen ((i, x) : rest) = case M.lookup (target - x) seen of
      Just j -> [j, i]
      Nothing -> go (M.insert x i seen) rest
