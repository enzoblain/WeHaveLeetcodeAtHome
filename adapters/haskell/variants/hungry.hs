module Solution where

import Data.Array.ST (newArray, runSTUArray)
import Data.Array.Unboxed ((!))

twoSum :: [Int] -> Int -> [Int]
-- Fills 2 GiB, far over the 256 MB limit.
twoSum nums target = [hog ! (2 ^ 27), 0]
  where
    hog = runSTUArray (newArray (0, 2 ^ 28) target)
