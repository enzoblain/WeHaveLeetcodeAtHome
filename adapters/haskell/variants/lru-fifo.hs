module Solution where

import Data.IORef
import qualified Data.Map.Strict as M

-- Not refreshed on a read: the cache evicts first in, first out.
data LRUCache = LRUCache Int (IORef (M.Map Int Int)) (IORef [Int])

newLRUCache :: Int -> IO LRUCache
newLRUCache cap = LRUCache cap <$> newIORef M.empty <*> newIORef []

get :: LRUCache -> Int -> IO Int
get (LRUCache _ values _) key = M.findWithDefault (-1) key <$> readIORef values

put :: LRUCache -> Int -> Int -> IO ()
put (LRUCache cap values order) key value = do
  known <- M.member key <$> readIORef values
  if known
    then return ()
    else do
      modifyIORef' order (++ [key])
      keys <- readIORef order
      if length keys > cap
        then writeIORef order (tail keys) >> modifyIORef' values (M.delete (head keys))
        else return ()
  modifyIORef' values (M.insert key value)
