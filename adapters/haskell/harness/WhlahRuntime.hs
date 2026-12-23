{-# LANGUAGE BangPatterns #-}
{-# LANGUAGE ExistentialQuantification #-}
{-# LANGUAGE ScopedTypeVariables #-}

-- | Static part of the Haskell harness for `whlah test`; the CLI writes it next to
-- the answer and a generated `WhlahMain.hs` that reads each test and calls the
-- answer. Only `base`, `array` and `bytestring`, which ship with GHC, are used: nothing is
-- downloaded to build an answer.
module WhlahRuntime
  ( Json
  , Value
  , Out (..)
  , Outcome
  , arg
  , opArg
  , arity
  , operations
  , the
  , unknown
  , measure
  , run
  ) where

import Control.Exception
import Control.Monad (when)
import qualified Data.ByteString as B
import qualified Data.ByteString.Char8 as C
import qualified Data.ByteString.Unsafe as U
import Data.Bits (shiftL, shiftR, (.&.), (.|.))
import Data.Char (chr, ord)
import Data.Array (listArray, (!))
import Data.IORef
import Data.Word (Word8)
import GHC.Clock (getMonotonicTimeNSec)
import GHC.IO.Handle (hDuplicate, hDuplicateTo)
import GHC.RTS.Flags (getGCFlags, minAllocAreaSize)
import GHC.Stats
import Numeric (readHex, showHex)
import System.Environment (getArgs)
import System.Exit
import System.IO
import System.IO.Unsafe (unsafePerformIO)
import System.Mem (getAllocationCounter, performMajorGC)
import WhlahTypes

-- | A tests file the harness cannot read: exit status 111, the CLI's own error.
newtype BadTest = BadTest String deriving (Show)

instance Exception BadTest

bad :: String -> a
bad = throw . BadTest

-- JSON: a small reader for the tests file. Numbers keep their text, so integers
-- are read exactly.

data Json
  = JNull
  | JBool Bool
  | JNum B.ByteString
  | JStr String
  | JArr [Json]
  | JObj [(String, Json)]

parse :: B.ByteString -> Json
parse s = case value 0 of
  (v, i) | skip i == n -> v
         | otherwise -> failAt (skip i) "trailing characters"
  where
    n = B.length s
    at :: Int -> Word8
    at i = U.unsafeIndex s i
    failAt :: Int -> String -> a
    failAt i what = bad ("invalid JSON at byte " ++ show i ++ ": " ++ what)
    skip !i
      | i < n, at i `elem` [32, 10, 13, 9] = skip (i + 1)
      | otherwise = i
    expect i word v
      | C.pack word `B.isPrefixOf` B.drop i s = (v, i + length word)
      | otherwise = failAt i ("expected " ++ word)
    value i0 =
      let i = skip i0
       in if i >= n
            then failAt i "unexpected end"
            else case chr (fromIntegral (at i)) of
              '{' -> object (i + 1)
              '[' -> array (i + 1)
              '"' -> let (str, j) = string (i + 1) in (JStr str, j)
              't' -> expect i "true" (JBool True)
              'f' -> expect i "false" (JBool False)
              'n' -> expect i "null" JNull
              _ -> number i
    number i =
      let j = i + B.length (C.takeWhile (`elem` "0123456789+-.eE") (B.drop i s))
       in if j == i then failAt i "unexpected character" else (JNum (B.take (j - i) (B.drop i s)), j)
    array i0 =
      let i = skip i0
       in if i < n && at i == 93 then (JArr [], i + 1) else items i []
    items i acc =
      let (v, j0) = value i
          j = skip j0
       in if j < n && at j == 44
            then items (j + 1) (v : acc)
            else if j < n && at j == 93
              then (JArr (reverse (v : acc)), j + 1)
              else failAt j "expected `,` or `]`"
    object i0 =
      let i = skip i0
       in if i < n && at i == 125 then (JObj [], i + 1) else fields i []
    fields i0 acc =
      let i = skip i0
       in if i >= n || at i /= 34
            then failAt i "expected a key"
            else
              let (k, j0) = string (i + 1)
                  j = skip j0
               in if j >= n || at j /= 58
                    then failAt j "expected `:`"
                    else
                      let (v, l0) = value (j + 1)
                          l = skip l0
                       in if l < n && at l == 44
                            then fields (l + 1) ((k, v) : acc)
                            else if l < n && at l == 125
                              then (JObj (reverse ((k, v) : acc)), l + 1)
                              else failAt l "expected `,` or `}`"
    -- A string from just after its opening quote: its characters and the index
    -- after its closing quote. UTF-8 is decoded here.
    string i0 = go i0 []
      where
        go !i acc
          | i >= n = failAt i "unterminated string"
          | otherwise = case at i of
              34 -> (reverse acc, i + 1)
              92 -> escape (i + 1) acc
              b | b < 0x80 -> go (i + 1) (chr (fromIntegral b) : acc)
                | otherwise -> let (c, j) = utf8 i b in go j (c : acc)
        escape i acc
          | i >= n = failAt i "unterminated string"
          | otherwise = case chr (fromIntegral (at i)) of
              'u' ->
                let code = hex4 (i + 1)
                 in if code >= 0xD800 && code < 0xDC00 && i + 6 < n && at (i + 5) == 92 && at (i + 6) == 117
                      then
                        let low = hex4 (i + 7)
                         in go (i + 11) (chr (0x10000 + ((code - 0xD800) `shiftL` 10) + ((low - 0xDC00) .&. 0x3FF)) : acc)
                      else go (i + 5) (safeChr code : acc)
              c -> case lookup c simple of
                Just e -> go (i + 1) (e : acc)
                Nothing -> failAt i "bad escape"
        simple = [('"', '"'), ('\\', '\\'), ('/', '/'), ('b', '\b'), ('f', '\f'), ('n', '\n'), ('r', '\r'), ('t', '\t')]
        hex4 i
          | i + 4 > n = failAt i "short \\u escape"
          | otherwise = case readHex (C.unpack (B.take 4 (B.drop i s))) of
              [(v, "")] -> v
              _ -> failAt i "bad \\u escape"
        safeChr code = if code >= 0xD800 && code < 0xE000 then '\xFFFD' else chr code
        utf8 i b =
          let count | b >= 0xF0 = 3 | b >= 0xE0 = 2 | otherwise = 1 :: Int
              first = fromIntegral b .&. (0xFF `shiftR` (count + 2)) :: Int
              cont = [fromIntegral (at (i + k)) .&. 0x3F | k <- [1 .. count], i + k < n]
           in if length cont /= count
                then failAt i "truncated UTF-8"
                else (safeChr (min 0x10FFFF (foldl (\a c -> a `shiftL` 6 .|. c) first cont)), i + count + 1)

-- | The value of key in a JSON object.
get :: Json -> String -> Maybe Json
get (JObj fields) key = lookup key fields
get _ _ = Nothing

expected :: String -> Json -> a
expected what j = bad ("expected " ++ what ++ ", got " ++ kind j)
  where
    kind JNull = "null"
    kind (JBool _) = "a boolean"
    kind (JNum _) = "a number"
    kind (JStr _) = "a string"
    kind (JArr _) = "an array"
    kind (JObj _) = "an object"

-- | A type the harness reads from the tests and writes back: its JSON form, and a
-- full evaluation (answers are lazy, and the measure must hold all their work).
-- Lists of characters are strings, as 'showList' does for 'Show'.
class Value a where
  fromJson :: Json -> a
  toJson :: a -> ShowS
  force :: a -> ()
  listFromJson :: Json -> [a]
  listFromJson (JArr items) = map fromJson items
  listFromJson j = expected "an array" j
  listToJson :: [a] -> ShowS
  listToJson xs = showChar '[' . commas (map toJson xs) . showChar ']'
  listForce :: [a] -> ()
  listForce = foldr (\x r -> force x `seq` r) ()

commas :: [ShowS] -> ShowS
commas [] = id
commas (x : xs) = x . foldr (\y r -> showChar ',' . y . r) id xs

instance Value () where
  fromJson _ = ()
  toJson () = showString "null"
  force () = ()

instance Value Int where
  fromJson j@(JNum t) = case C.readInt t of
    Just (v, rest) | B.null rest -> v
    _ -> expected "an integer that fits in `Int`" j
  fromJson j = expected "an integer" j
  toJson = shows
  force !_ = ()

instance Value Integer where
  fromJson j@(JNum t) = case C.readInteger t of
    Just (v, rest) | B.null rest -> v
    _ -> expected "an integer" j
  fromJson j = expected "an integer" j
  toJson = shows
  force !_ = ()

instance Value Double where
  fromJson j@(JNum t) = case reads (C.unpack t) of
    [(v, "")] -> v
    _ -> expected "a number" j
  fromJson j = expected "a number" j
  toJson v
    -- Not valid JSON: named in a string, which no float expected output equals.
    | isNaN v = showString "\"NaN\""
    | isInfinite v = showString (if v > 0 then "\"Infinity\"" else "\"-Infinity\"")
    | otherwise = shows v
  force !_ = ()

instance Value Bool where
  fromJson (JBool b) = b
  fromJson j = expected "a boolean" j
  toJson b = showString (if b then "true" else "false")
  force !_ = ()

instance Value Char where
  fromJson (JStr [c]) = c
  fromJson j = expected "a one-character string" j
  toJson c = listToJson [c]
  force !_ = ()
  listFromJson (JStr str) = str
  listFromJson j = expected "a string" j
  listToJson str = showChar '"' . foldr (\c r -> escape c . r) id str . showChar '"'
    where
      escape '"' = showString "\\\""
      escape '\\' = showString "\\\\"
      escape '\n' = showString "\\n"
      escape '\r' = showString "\\r"
      escape '\t' = showString "\\t"
      escape c
        | ord c < 0x20 = showString "\\u00" . showString (if ord c < 0x10 then "0" else "") . showHex (ord c)
        -- A lone surrogate has no UTF-8 form: it becomes U+FFFD, which is never expected.
        | ord c >= 0xD800 && ord c <= 0xDFFF = showChar '\xFFFD'
        | otherwise = showChar c
  listForce = foldr seq ()

instance Value a => Value [a] where
  fromJson = listFromJson
  toJson = listToJson
  force = listForce

-- | Above this many nodes a returned tree is taken for a cycle.
maxNodes :: Int
maxNodes = 50000000

instance Value Tree where
  -- A tree from its level-order array, @null@ marking missing children.
  -- The k-th node present has its children at items 2k+1 and 2k+2.
  fromJson (JArr items) = node 0
    where
      m = length items
      arr = listArray (0, m - 1) items
      ranks = listArray (0, m - 1) (scanl (\k v -> if isNull v then k else k + 1) 0 items)
      node i
        | i >= m || isNull (arr ! i) = Nil
        | otherwise = let k = ranks ! i :: Int in Node (fromJson (arr ! i)) (node (2 * k + 1)) (node (2 * k + 2))
      isNull JNull = True
      isNull _ = False
  fromJson j = expected "an array" j
  -- Level order with null gaps, trailing ones cut; an empty tree is [].
  toJson root = showChar '[' . commas (map item (reverse (trim (walk 0 [root] [])))) . showChar ']'
    where
      walk count level acc
        | count > maxNodes = error "the returned tree does not end (a cycle?)"
        | all isNil level = acc'
        | otherwise = walk (count + length level) (concatMap kids level) acc'
        where
          acc' = reverse level ++ acc
      kids (Node _ l r) = [l, r]
      kids Nil = []
      isNil Nil = True
      isNil _ = False
      trim = dropWhile isNil
      item Nil = showString "null"
      item (Node v _ _) = shows v
  force Nil = ()
  force (Node !_ l r) = force l `seq` force r

-- | A result of a design operation, written after the measure.
data Out = forall a. Value a => Out a

instance Value Out where
  fromJson _ = bad "an output cannot be read"
  toJson (Out a) = toJson a
  force (Out a) = force a

-- | The argument name of a function test, fully evaluated.
arg :: Value a => Json -> String -> IO a
arg input name = case get input name of
  Nothing -> throwIO (BadTest ("the input has no `" ++ name ++ "`"))
  Just v -> evaluate (forced v) `catch` \(BadTest m) -> throwIO (BadTest ("`" ++ name ++ "`: " ++ m))

forced :: Value a => Json -> a
forced v = let x = fromJson v in force x `seq` x

-- | Argument index of operation op of a design test, fully evaluated.
opArg :: Value a => [Json] -> Int -> String -> IO a
opArg args index op = evaluate (forced (args !! index)) `catch` \(BadTest m) -> throwIO (BadTest (op ++ ": " ++ m))

-- | Checks that operation op of a design test has count arguments.
arity :: [Json] -> Int -> String -> IO ()
arity args count op =
  when (length args /= count) $
    throwIO (BadTest (op ++ " takes " ++ show count ++ " arguments, got " ++ show (length args)))

-- | The operations of a design test as (name, arguments), checked against the
-- class name.
operations :: Json -> String -> IO [(String, [Json])]
operations input cls = case (get input "operations", get input "arguments") of
  (Just (JArr ops), Just (JArr args)) -> do
    when (length ops /= length args || null ops) $
      throwIO (BadTest "`operations` and `arguments` differ in length")
    mapM check (zip3 [0 :: Int ..] ops args)
  _ -> throwIO (BadTest "a design test needs `operations` and `arguments`")
  where
    check (i, JStr name, JArr a) = do
      when ((i == 0) /= (name == cls)) $
        throwIO (BadTest ("operation " ++ show i ++ " is `" ++ name ++ "`: the class must be made first, and once"))
      return (name, a)
    check (i, _, _) = throwIO (BadTest ("operation " ++ show i ++ " is malformed"))

-- | The object of a design test, made by its first operation.
the :: IORef (Maybe a) -> IO a
the obj = maybe (error "no object") return =<< readIORef obj

-- | An operation of a design test the class does not have.
unknown :: String -> IO a
unknown name = throwIO (BadTest ("unknown operation `" ++ name ++ "`"))

-- Measure.

-- | The result of one test: its output as JSON text, the time of the call and the
-- peak of the memory it took.
data Outcome = Outcome String Int Int

-- | Times call, the answer evaluated in full, and measures the memory it takes,
-- then writes its result outside the measure. A major collection first leaves
-- only what is alive (the inputs, mostly). The memory taken is how far the live
-- data grew above that (after the last collection of the call, or the new peak
-- of the major ones), plus what the call allocated, at most the nursery's size:
-- small allocations live there until they are collected. A large array that lived between
-- two collections shows only in what the RTS took from the system, which counts when it is
-- more.
-- The inputs are ready here: a marker line tells the CLI, whose clock starts there, so
-- reading them is never part of the answer's time.
measure :: Value a => IO a -> IO Outcome
measure call = do
  performMajorGC
  writeResult "whlah-loaded"
  before <- getRTSStats
  -- Counts down as this thread allocates, unlike the statistics, which only
  -- move at a collection.
  counter <- getAllocationCounter
  started <- getMonotonicTimeNSec
  result <- call
  _ <- evaluate (force result)
  ended <- getMonotonicTimeNSec
  counted <- getAllocationCounter
  after <- getRTSStats
  nursery <- (* 4096) . fromIntegral . minAllocAreaSize <$> getGCFlags
  let base = gcdetails_live_bytes (gc before)
      lastLive = if gcs after > gcs before then gcdetails_live_bytes (gc after) else base
      majorPeak = if max_live_bytes after > max_live_bytes before then max_live_bytes after else 0
      grown = fromIntegral (max lastLive majorPeak) - fromIntegral base :: Int
      allocated = fromIntegral (counter - counted) :: Int
      -- The highest of the program so far, so this call's only when it rose.
      held = if max_mem_in_use_bytes after > max_mem_in_use_bytes before then max_mem_in_use_bytes after else gcdetails_mem_in_use_bytes (gc after)
      taken = fromIntegral held - fromIntegral (gcdetails_mem_in_use_bytes (gc before)) :: Int
      bytes = max taken (max 0 grown + min allocated nursery)
  -- Rounded up: a test that allocates anything shows at least 1 KB.
  return (Outcome (toJson result "") (fromIntegral (ended - started)) ((bytes + 1023) `div` 1024))

-- | Where the result lines go: a copy of the real standard output, set by 'run'.
resultsHandle :: IORef Handle
resultsHandle = unsafePerformIO (newIORef stdout)
{-# NOINLINE resultsHandle #-}

writeResult :: String -> IO ()
writeResult line = do
  results <- readIORef resultsHandle
  hPutStr results (line ++ "\n")
  hFlush results

badTests :: String -> IO a
badTests message = do
  hPutStrLn stderr ("whlah harness: " ++ message ++ "\nwhlah-harness-failure")
  exitWith (ExitFailure 111)

-- | The next line of the tests file. It is read one test at a time so that only the
-- running one is in memory: the CLI writes @{"tests":[@, each test on a line of its own
-- (all but the last end with a comma), then @]}@.
nextLine :: Handle -> IO B.ByteString
nextLine file = B.hGetLine file `catch` \(e :: IOException) -> throwIO (BadTest ("the tests file is cut: " ++ show e))

-- | The next test, or nothing after the last one.
nextTest :: Handle -> IO (Maybe Json)
nextTest file = do
  line <- nextLine file
  if line == C.pack "]}"
    then return Nothing
    else Just <$> evaluate (parse (if C.pack "," `B.isSuffixOf` line then B.init line else line))

-- | Runs every test of the file named on the command line through runCase,
-- printing one JSON line per test ({"test":0,"output":...,"ns":...,"kb":...}).
run :: (Json -> IO Outcome) -> IO ()
run runCase = do
  argv <- getArgs
  path <- case argv of
    [p] -> return p
    _ -> badTests "usage: harness <tests.json>"
  file <- openBinaryFile path ReadMode `catch` \(e :: IOException) -> badTests ("cannot read " ++ show e)
  header <- nextLine file `catch` \(BadTest m) -> badTests (path ++ ": " ++ m)
  when (header /= C.pack "{\"tests\":[") $ badTests (path ++ ": the tests file does not start with `tests`")
  -- The answer's printing goes to stderr so it never mixes with the results,
  -- which keep a copy of the real standard output.
  hFlush stdout
  results <- hDuplicate stdout
  hSetEncoding results utf8
  writeIORef resultsHandle results
  hDuplicateTo stderr stdout
  hSetEncoding stderr utf8
  let next i = do
        more <- try $ nextTest file >>= \test -> case test of
          Nothing -> return Nothing
          Just found -> case get found "input" of
            Nothing -> throwIO (BadTest "it has no input")
            Just input -> do
              Outcome out ns kb <- runCase input
              _ <- evaluate (length out)
              return (Just (out, ns, kb))
        case more of
          Right Nothing -> return ()
          Right (Just (out, ns, kb)) -> do
            writeResult ("{\"test\":" ++ show i ++ ",\"output\":" ++ out ++ ",\"ns\":" ++ show ns ++ ",\"kb\":" ++ show kb ++ "}")
            next (i + 1)
          Left e
            | Just (BadTest m) <- fromException e -> badTests ("test " ++ show i ++ ": " ++ m)
            | Just (code :: ExitCode) <- fromException e -> throwIO code
            | otherwise -> do
                hFlush stdout
                hPutStrLn stderr ("uncaught exception: " ++ displayException e)
                exitWith (ExitFailure 1)
  next (0 :: Int)
  hFlush stdout
