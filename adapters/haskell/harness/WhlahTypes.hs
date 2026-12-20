-- | Node type of the Haskell harness for `whlah test`. The starter of a problem
-- with trees imports it; linked lists are plain lists, `[Int]`.
module WhlahTypes (Tree (..)) where

-- | A binary tree: 'Nil' is the empty tree.
data Tree = Nil | Node Int Tree Tree
  deriving (Eq, Ord, Show)
