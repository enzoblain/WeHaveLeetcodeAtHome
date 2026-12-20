module Solution where

import Data.IORef
import qualified Data.Map.Strict as M

-- Each key keeps its value and the tick of its last use; the ticks map gives the
-- least recently used key.
data LRUCache = LRUCache
  { capacity :: Int
  , clock :: IORef Int
  , entries :: IORef (M.Map Int (Int, Int))
  , ticks :: IORef (M.Map Int Int)
  }

newLRUCache :: Int -> IO LRUCache
newLRUCache cap = LRUCache cap <$> newIORef 0 <*> newIORef M.empty <*> newIORef M.empty

touch :: LRUCache -> Int -> Int -> IO ()
touch cache key value = do
  now <- readIORef (clock cache)
  writeIORef (clock cache) $! now + 1
  old <- M.lookup key <$> readIORef (entries cache)
  case old of
    Just (_, tick) -> modifyIORef' (ticks cache) (M.delete tick)
    Nothing -> return ()
  modifyIORef' (entries cache) (M.insert key (value, now))
  modifyIORef' (ticks cache) (M.insert now key)

get :: LRUCache -> Int -> IO Int
get cache key = do
  found <- M.lookup key <$> readIORef (entries cache)
  case found of
    Just (value, _) -> touch cache key value >> return value
    Nothing -> return (-1)

put :: LRUCache -> Int -> Int -> IO ()
put cache key value = do
  touch cache key value
  size <- M.size <$> readIORef (entries cache)
  if size > capacity cache
    then do
      Just ((_, oldest), rest) <- M.minViewWithKey <$> readIORef (ticks cache)
      writeIORef (ticks cache) rest
      modifyIORef' (entries cache) (M.delete oldest)
    else return ()
