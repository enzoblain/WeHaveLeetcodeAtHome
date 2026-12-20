module Solution where

smallestNumber :: Int -> String
smallestNumber 1 = "1"
smallestNumber n = go n [9, 8 .. 2] []
  where
    go 1 _ digits = concatMap show digits
    go _ [] _ = "-1"
    go m (d : ds) digits
      | m `mod` d == 0 = go (m `div` d) (d : ds) (d : digits)
      | otherwise = go m ds digits
