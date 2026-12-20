module Solution where

import WhlahTypes (Tree (..))

maxDepth :: Tree -> Int
maxDepth Nil = 0
maxDepth (Node _ left right) = 1 + max (maxDepth left) (maxDepth right)
