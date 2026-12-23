// Static part of the C++ harness for `whlah test`; the CLI writes it as
// `whlah_runtime.hpp` next to the answer and a generated `main.cpp` that includes
// it, then the answer. Only the standard library is used: nothing is downloaded
// to build an answer.
#pragma once

// What LeetCode includes before the answer (`<bits/stdc++.h>` is GCC's alone).
#include <algorithm>
#include <array>
#include <atomic>
#include <bit>
#include <bitset>
#include <cassert>
#include <cctype>
#include <cerrno>
#include <chrono>
#include <climits>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <functional>
#include <iostream>
#include <iterator>
#include <limits>
#include <list>
#include <map>
#include <memory>
#include <new>
#include <numeric>
#include <optional>
#include <queue>
#include <random>
#include <set>
#include <sstream>
#include <stack>
#include <string>
#include <string_view>
#include <tuple>
#include <type_traits>
#include <typeinfo>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

#include <cxxabi.h>
#include <pthread.h>
#include <unistd.h>

using namespace std;

// Node types, as LeetCode defines them: the answer only names them.

/// Definition for singly-linked list.
struct ListNode {
    long long val;
    ListNode *next;
    ListNode() : val(0), next(nullptr) {}
    ListNode(long long x) : val(x), next(nullptr) {}
    ListNode(long long x, ListNode *next) : val(x), next(next) {}
};

/// Definition for a binary tree node.
struct TreeNode {
    long long val;
    TreeNode *left;
    TreeNode *right;
    TreeNode() : val(0), left(nullptr), right(nullptr) {}
    TreeNode(long long x) : val(x), left(nullptr), right(nullptr) {}
    TreeNode(long long x, TreeNode *left, TreeNode *right) : val(x), left(left), right(right) {}
};

// Memory: every `new` of the program goes through this counter, so the peak of a
// test is exact and does not depend on how malloc reuses pages. Each block keeps
// its size and the address malloc gave in the 16 bytes before it, so the unsized
// `delete` knows what to subtract.
namespace whlah {
inline std::atomic<size_t> live{0};
inline std::atomic<size_t> peak{0};

inline void *allocate(size_t size, size_t align) {
    if (align < 16) align = 16;
    void *raw = std::malloc(size + align);
    if (raw == nullptr) return nullptr;
    uintptr_t at = (reinterpret_cast<uintptr_t>(raw) + 16 + align - 1) & ~(uintptr_t)(align - 1);
    size_t *header = reinterpret_cast<size_t *>(at) - 2;
    header[0] = size;
    header[1] = reinterpret_cast<uintptr_t>(raw);
    size_t now = live.fetch_add(size, std::memory_order_relaxed) + size;
    size_t high = peak.load(std::memory_order_relaxed);
    while (now > high && !peak.compare_exchange_weak(high, now, std::memory_order_relaxed)) {
    }
    return reinterpret_cast<void *>(at);
}

inline void release(void *p) {
    if (p == nullptr) return;
    size_t *header = static_cast<size_t *>(p) - 2;
    live.fetch_sub(header[0], std::memory_order_relaxed);
    std::free(reinterpret_cast<void *>(header[1]));
}

inline void *allocate_or_throw(size_t size, size_t align) {
    void *p = allocate(size, align);
    if (p == nullptr) throw std::bad_alloc();
    return p;
}
}  // namespace whlah

void *operator new(size_t n) { return whlah::allocate_or_throw(n, 16); }
void *operator new[](size_t n) { return whlah::allocate_or_throw(n, 16); }
void *operator new(size_t n, std::align_val_t a) { return whlah::allocate_or_throw(n, size_t(a)); }
void *operator new[](size_t n, std::align_val_t a) { return whlah::allocate_or_throw(n, size_t(a)); }
void *operator new(size_t n, const std::nothrow_t &) noexcept { return whlah::allocate(n, 16); }
void *operator new[](size_t n, const std::nothrow_t &) noexcept { return whlah::allocate(n, 16); }
void *operator new(size_t n, std::align_val_t a, const std::nothrow_t &) noexcept {
    return whlah::allocate(n, size_t(a));
}
void *operator new[](size_t n, std::align_val_t a, const std::nothrow_t &) noexcept {
    return whlah::allocate(n, size_t(a));
}
void operator delete(void *p) noexcept { whlah::release(p); }
void operator delete[](void *p) noexcept { whlah::release(p); }
void operator delete(void *p, size_t) noexcept { whlah::release(p); }
void operator delete[](void *p, size_t) noexcept { whlah::release(p); }
void operator delete(void *p, std::align_val_t) noexcept { whlah::release(p); }
void operator delete[](void *p, std::align_val_t) noexcept { whlah::release(p); }
void operator delete(void *p, size_t, std::align_val_t) noexcept { whlah::release(p); }
void operator delete[](void *p, size_t, std::align_val_t) noexcept { whlah::release(p); }
void operator delete(void *p, const std::nothrow_t &) noexcept { whlah::release(p); }
void operator delete[](void *p, const std::nothrow_t &) noexcept { whlah::release(p); }
void operator delete(void *p, std::align_val_t, const std::nothrow_t &) noexcept { whlah::release(p); }
void operator delete[](void *p, std::align_val_t, const std::nothrow_t &) noexcept {
    whlah::release(p);
}

namespace whlah {

/// A tests file the harness cannot read: exit status 111, the CLI's own error. Not a
/// `std::exception`, so an answer's `catch` never takes it for its own.
struct BadTest {
    std::string message;
};

[[noreturn]] inline void bad_tests(const std::string &message) {
    std::fprintf(stderr, "whlah harness: %s\nwhlah-harness-failure\n", message.c_str());
    std::fflush(stderr);
    std::_Exit(111);
}

/// Where the result lines go: a copy of the real standard output.
inline int results = -1;

inline void write_result(const std::string &line) {
    size_t done = 0;
    while (done < line.size()) {
        ssize_t n = ::write(results, line.data() + done, line.size() - done);
        if (n <= 0) bad_tests("cannot write the results");
        done += size_t(n);
    }
}

/// Tells the CLI that the inputs of the test are ready: its clock starts here, so
/// reading them is never part of the answer's time.
inline void loaded() { write_result("whlah-loaded\n"); }

/// The result of one test: its output as JSON text, the time of the call and the
/// peak of the memory allocated during it.
struct Outcome {
    std::string text;
    long long ns;
    size_t kb;
};

/// Times `call` and measures the memory it allocates, then writes its result with
/// `write`, outside the measure. What was alive before (inputs, leaks of earlier
/// tests) is not counted.
template <class Call, class Write>
Outcome measure(Call call, Write write) {
    size_t before = live.load(std::memory_order_relaxed);
    peak.store(before, std::memory_order_relaxed);
    auto started = std::chrono::steady_clock::now();
    auto result = call();
    auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(
                  std::chrono::steady_clock::now() - started)
                  .count();
    size_t high = peak.load(std::memory_order_relaxed);
    Outcome outcome{std::string(), (long long)ns, 0};
    write(result, outcome.text);
    // Rounded up: a test that allocates anything shows at least 1 KB.
    outcome.kb = (high > before ? high - before + 1023 : 0) / 1024;
    return outcome;
}

// JSON: a small reader for the tests file. Numbers keep their text, so integers
// stay exact whatever their size.

struct Json {
    enum Kind { Null, Bool, Num, Str, Arr, Obj } kind = Null;
    bool flag = false;
    /// The text of a number, or the value of a string.
    std::string text;
    /// The items of an array, or the values of an object.
    std::vector<Json> items;
    /// The keys of an object, in the order of `items`.
    std::vector<std::string> keys;

    /// The value of `key` in an object, or null.
    const Json *get(const std::string &key) const {
        if (kind != Obj) return nullptr;
        for (size_t i = 0; i < keys.size(); i++)
            if (keys[i] == key) return &items[i];
        return nullptr;
    }
};

class Parser {
   public:
    explicit Parser(const std::string &text) : s(text) {}

    /// Parses the whole text as one JSON value.
    Json document() {
        Json value = parse();
        space();
        if (at != s.size()) fail("trailing characters");
        return value;
    }

   private:
    const std::string &s;
    size_t at = 0;

    [[noreturn]] void fail(const std::string &what) {
        throw BadTest{what + " at byte " + std::to_string(at)};
    }

    void space() {
        while (at < s.size() && (s[at] == ' ' || s[at] == '\t' || s[at] == '\n' || s[at] == '\r'))
            at++;
    }

    bool eat(char c) {
        space();
        if (at < s.size() && s[at] == c) {
            at++;
            return true;
        }
        return false;
    }

    Json word(const char *w, Json value) {
        size_t n = std::strlen(w);
        if (s.compare(at, n, w) != 0) fail("unexpected word");
        at += n;
        return value;
    }

    Json parse() {
        space();
        if (at >= s.size()) fail("unexpected end");
        char c = s[at];
        Json out;
        if (c == 'n') return word("null", out);
        if (c == 't' || c == 'f') {
            out.kind = Json::Bool;
            out.flag = c == 't';
            return word(c == 't' ? "true" : "false", out);
        }
        if (c == '"') {
            out.kind = Json::Str;
            out.text = string_value();
            return out;
        }
        if (c == '[') {
            at++;
            out.kind = Json::Arr;
            if (eat(']')) return out;
            while (true) {
                out.items.push_back(parse());
                if (eat(']')) return out;
                if (!eat(',')) fail("expected `,` or `]`");
            }
        }
        if (c == '{') {
            at++;
            out.kind = Json::Obj;
            if (eat('}')) return out;
            while (true) {
                space();
                if (at >= s.size() || s[at] != '"') fail("expected a key");
                out.keys.push_back(string_value());
                if (!eat(':')) fail("expected `:`");
                out.items.push_back(parse());
                if (eat('}')) return out;
                if (!eat(',')) fail("expected `,` or `}`");
            }
        }
        if (c == '-' || (c >= '0' && c <= '9')) {
            size_t start = at;
            while (at < s.size() && (std::strchr("+-.eE", s[at]) != nullptr || (s[at] >= '0' && s[at] <= '9')))
                at++;
            out.kind = Json::Num;
            out.text = s.substr(start, at - start);
            return out;
        }
        fail("unexpected character");
    }

    unsigned hex4() {
        if (at + 4 > s.size()) fail("cut \\u escape");
        unsigned code = 0;
        for (int i = 0; i < 4; i++) {
            char h = s[at++];
            code <<= 4;
            if (h >= '0' && h <= '9') code |= h - '0';
            else if (h >= 'a' && h <= 'f') code |= h - 'a' + 10;
            else if (h >= 'A' && h <= 'F') code |= h - 'A' + 10;
            else fail("bad \\u escape");
        }
        return code;
    }

    static void utf8(std::string &out, unsigned code) {
        if (code < 0x80) {
            out += char(code);
        } else if (code < 0x800) {
            out += char(0xC0 | (code >> 6));
            out += char(0x80 | (code & 0x3F));
        } else if (code < 0x10000) {
            out += char(0xE0 | (code >> 12));
            out += char(0x80 | ((code >> 6) & 0x3F));
            out += char(0x80 | (code & 0x3F));
        } else {
            out += char(0xF0 | (code >> 18));
            out += char(0x80 | ((code >> 12) & 0x3F));
            out += char(0x80 | ((code >> 6) & 0x3F));
            out += char(0x80 | (code & 0x3F));
        }
    }

    std::string string_value() {
        at++;
        std::string out;
        while (true) {
            if (at >= s.size()) fail("unterminated string");
            char c = s[at++];
            if (c == '"') return out;
            if (c != '\\') {
                out += c;
                continue;
            }
            if (at >= s.size()) fail("unterminated string");
            char e = s[at++];
            switch (e) {
                case '"': out += '"'; break;
                case '\\': out += '\\'; break;
                case '/': out += '/'; break;
                case 'b': out += '\b'; break;
                case 'f': out += '\f'; break;
                case 'n': out += '\n'; break;
                case 'r': out += '\r'; break;
                case 't': out += '\t'; break;
                case 'u': {
                    unsigned code = hex4();
                    if (code >= 0xD800 && code < 0xDC00 && s.compare(at, 2, "\\u") == 0) {
                        at += 2;
                        unsigned low = hex4();
                        code = 0x10000 + ((code - 0xD800) << 10) + ((low - 0xDC00) & 0x3FF);
                    }
                    utf8(out, code);
                    break;
                }
                default: fail("bad escape");
            }
        }
    }
};

[[noreturn]] inline void expected(const char *what, const Json &json) {
    static const char *kinds[] = {"null", "a boolean", "a number", "a string", "an array", "an object"};
    throw BadTest{std::string("expected ") + what + ", got " + kinds[json.kind]};
}

// Values of the answer's types made from their JSON form in the tests.

inline void from_json(const Json &j, long long &v) {
    if (j.kind != Json::Num) expected("an integer", j);
    errno = 0;
    char *end = nullptr;
    v = std::strtoll(j.text.c_str(), &end, 10);
    if (errno != 0 || *end != '\0') expected("an integer", j);
}

inline void from_json(const Json &j, double &v) {
    if (j.kind != Json::Num) expected("a number", j);
    v = std::strtod(j.text.c_str(), nullptr);
}

inline void from_json(const Json &j, bool &v) {
    if (j.kind != Json::Bool) expected("a boolean", j);
    v = j.flag;
}

inline void from_json(const Json &j, std::string &v) {
    if (j.kind != Json::Str) expected("a string", j);
    v = j.text;
}

inline void from_json(const Json &j, ListNode *&head);
inline void from_json(const Json &j, TreeNode *&root);

template <class T>
void from_json(const Json &j, std::vector<T> &v) {
    if (j.kind != Json::Arr) expected("an array", j);
    v.clear();
    v.reserve(j.items.size());
    for (const Json &item : j.items) {
        T x{};
        from_json(item, x);
        v.push_back(std::move(x));
    }
}

inline void from_json(const Json &j, ListNode *&head) {
    std::vector<long long> values;
    from_json(j, values);
    head = nullptr;
    for (size_t i = values.size(); i-- > 0;) head = new ListNode(values[i], head);
}

/// A tree from its level-order array, `null` marking missing children.
inline void from_json(const Json &j, TreeNode *&root) {
    if (j.kind != Json::Arr) expected("an array", j);
    root = nullptr;
    auto value = [](const Json &item, TreeNode *&node) {
        node = nullptr;
        if (item.kind == Json::Null) return;
        long long v;
        from_json(item, v);
        node = new TreeNode(v);
    };
    if (j.items.empty()) return;
    value(j.items[0], root);
    if (root == nullptr) return;
    std::deque<TreeNode *> parents{root};
    size_t i = 1;
    while (i < j.items.size() && !parents.empty()) {
        TreeNode *parent = parents.front();
        parents.pop_front();
        for (TreeNode **child : {&parent->left, &parent->right}) {
            if (i < j.items.size()) {
                value(j.items[i], *child);
                if (*child != nullptr) parents.push_back(*child);
            }
            i++;
        }
    }
}

// Values of the answer's types written as JSON.

/// Any integer type, so an answer returning `int` instead of `long long` still fits.
template <class T>
    requires(std::is_integral_v<T> && !std::is_same_v<T, bool>)
void to_json(T v, std::string &out) {
    out += std::to_string(v);
}

inline void to_json(double v, std::string &out) {
    if (!std::isfinite(v)) {
        // Not valid JSON: named in a string, which no float expected output equals.
        out += std::isnan(v) ? "\"NaN\"" : (v > 0 ? "\"Infinity\"" : "\"-Infinity\"");
        return;
    }
    char buffer[32];
    std::snprintf(buffer, sizeof buffer, "%.17g", v);
    out += buffer;
}

inline void to_json(bool v, std::string &out) { out += v ? "true" : "false"; }

inline void to_json(const std::string &v, std::string &out) {
    out += '"';
    for (unsigned char c : v) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) {
                    char buffer[8];
                    std::snprintf(buffer, sizeof buffer, "\\u%04x", c);
                    out += buffer;
                } else {
                    out += char(c);
                }
        }
    }
    out += '"';
}

/// Above this many nodes a returned list or tree is taken for a cycle.
constexpr size_t max_nodes = 50000000;

/// A list as an array; an empty list is `[]`, as in the tests.
inline void to_json(const ListNode *node, std::string &out) {
    out += '[';
    size_t count = 0;
    for (; node != nullptr; node = node->next) {
        if (count++ > 0) out += ',';
        if (count > max_nodes) throw std::runtime_error("the returned list does not end (a cycle?)");
        to_json(node->val, out);
    }
    out += ']';
}

/// Level order with `null` gaps, trailing ones cut; an empty tree is `[]`.
inline void to_json(const TreeNode *root, std::string &out) {
    std::vector<const TreeNode *> items;
    std::vector<const TreeNode *> level{root};
    while (!level.empty()) {
        std::vector<const TreeNode *> following;
        bool any = false;
        for (const TreeNode *node : level) {
            items.push_back(node);
            if (node != nullptr) {
                following.push_back(node->left);
                following.push_back(node->right);
                any = any || node->left != nullptr || node->right != nullptr;
            }
        }
        if (items.size() > max_nodes) throw std::runtime_error("the returned tree does not end (a cycle?)");
        if (!any) break;
        level = std::move(following);
    }
    while (!items.empty() && items.back() == nullptr) items.pop_back();
    out += '[';
    for (size_t i = 0; i < items.size(); i++) {
        if (i > 0) out += ',';
        if (items[i] == nullptr) out += "null";
        else to_json(items[i]->val, out);
    }
    out += ']';
}

template <class T>
void to_json(const std::vector<T> &v, std::string &out) {
    out += '[';
    bool first = true;
    for (const auto &item : v) {
        if (!first) out += ',';
        first = false;
        to_json(static_cast<const T &>(item), out);
    }
    out += ']';
}

/// The argument `name` of a function test.
template <class T>
T arg(const Json &input, const char *name) {
    const Json *value = input.get(name);
    if (value == nullptr) throw BadTest{std::string("the input has no `") + name + "`"};
    T v{};
    try {
        from_json(*value, v);
    } catch (BadTest &e) {
        throw BadTest{std::string("`") + name + "`: " + e.message};
    }
    return v;
}

/// Argument `index` of operation `op` of a design test.
template <class T>
T op_arg(const Json &args, size_t index, const std::string &op) {
    T v{};
    try {
        from_json(args.items[index], v);
    } catch (BadTest &e) {
        throw BadTest{op + ": " + e.message};
    }
    return v;
}

/// Checks that operation `op` of a design test has `count` arguments.
inline void arity(const Json &args, size_t count, const std::string &op) {
    if (args.items.size() != count)
        throw BadTest{op + " takes " + std::to_string(count) + " arguments, got " +
                      std::to_string(args.items.size())};
}

/// One operation of a design test: its name and its arguments.
struct Operation {
    const std::string *name;
    const Json *args;
};

/// The operations of a design test, checked against the class name.
inline std::vector<Operation> operations(const Json &input, const std::string &cls) {
    const Json *ops = input.get("operations");
    const Json *args = input.get("arguments");
    if (ops == nullptr || args == nullptr || ops->kind != Json::Arr || args->kind != Json::Arr)
        throw BadTest{"a design test needs `operations` and `arguments`"};
    if (ops->items.size() != args->items.size() || ops->items.empty())
        throw BadTest{"`operations` and `arguments` differ in length"};
    std::vector<Operation> out;
    for (size_t i = 0; i < ops->items.size(); i++) {
        const Json &op = ops->items[i];
        const Json &arg = args->items[i];
        if (op.kind != Json::Str || arg.kind != Json::Arr)
            throw BadTest{"operation " + std::to_string(i) + " is malformed"};
        if ((i == 0) != (op.text == cls))
            throw BadTest{"operation " + std::to_string(i) + " is `" + op.text +
                          "`: the class must be made first, and once"};
        out.push_back({&op.text, &arg});
    }
    return out;
}

/// The tests file, read one test at a time so that only the running one is in memory:
/// the CLI writes `{"tests":[`, each test on a line of its own (all but the last end
/// with a comma), then `]}`.
class Tests {
   public:
    explicit Tests(const char *path) : file(std::fopen(path, "rb")) {
        if (file == nullptr) bad_tests(std::string("cannot read ") + path);
        if (line() != "{\"tests\":[") throw BadTest{"the tests file does not start with `tests`"};
    }

    /// Reads the next test into `test`; false after the last one.
    bool next(Json &test) {
        std::string text = line();
        if (text == "]}") return false;
        if (!text.empty() && text.back() == ',') text.pop_back();
        test = Parser(text).document();
        return true;
    }

   private:
    std::FILE *file;

    std::string line() {
        char *buffer = nullptr;
        size_t capacity = 0;
        ssize_t n = ::getline(&buffer, &capacity, file);
        if (n < 0) throw BadTest{"the tests file is cut"};
        if (n > 0 && buffer[n - 1] == '\n') n--;
        std::string text(buffer, size_t(n));
        std::free(buffer);
        return text;
    }
};

/// What the answer's thread runs: every test through `run_case`.
struct Job {
    const char *path;
    Outcome (*run_case)(const Json &);
};

inline void *run_tests(void *data) {
    Job &job = *static_cast<Job *>(data);
    std::optional<Tests> tests;
    try {
        tests.emplace(job.path);
    } catch (BadTest &e) {
        bad_tests(std::string(job.path) + ": " + e.message);
    }
    for (size_t i = 0;; i++) {
        Outcome outcome;
        try {
            Json test;
            if (!tests->next(test)) break;
            const Json *input = test.get("input");
            if (input == nullptr) bad_tests("test " + std::to_string(i) + " has no input");
            outcome = job.run_case(*input);
        } catch (BadTest &e) {
            bad_tests("test " + std::to_string(i) + ": " + e.message);
        } catch (std::exception &e) {
            std::cout.flush();
            // The type says what went wrong (`std::out_of_range`), `what()` where.
            int status = 0;
            char *type = abi::__cxa_demangle(typeid(e).name(), nullptr, nullptr, &status);
            std::fprintf(stderr, "uncaught exception %s: %s\n", status == 0 ? type : typeid(e).name(), e.what());
            std::fflush(stderr);
            std::_Exit(1);
        } catch (...) {
            std::cout.flush();
            std::fprintf(stderr, "uncaught exception\n");
            std::fflush(stderr);
            std::_Exit(1);
        }
        write_result("{\"test\":" + std::to_string(i) + ",\"output\":" + outcome.text +
                     ",\"ns\":" + std::to_string(outcome.ns) + ",\"kb\":" + std::to_string(outcome.kb) + "}\n");
    }
    return nullptr;
}

/// Runs every test of the file named on the command line through `run_case`,
/// printing one JSON line per test (`{"test":0,"output":...,"ns":...,"kb":...}`).
[[noreturn]] inline void run(int argc, char **argv, Outcome (*run_case)(const Json &)) {
    if (argc != 2) bad_tests("usage: harness <tests.json>");
    // The answer's printing goes to stderr so it never mixes with the results,
    // which keep a copy of the real standard output.
    std::fflush(stdout);
    results = ::dup(1);
    if (results < 0 || ::dup2(2, 1) < 0) bad_tests("cannot redirect the standard output");
    Job job{argv[1], run_case};
    // Recursive answers on deep lists and trees need a large stack.
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setstacksize(&attr, size_t(512) << 20);
    pthread_t worker;
    if (pthread_create(&worker, &attr, run_tests, &job) != 0) bad_tests("cannot start the answer's thread");
    pthread_join(worker, nullptr);
    std::cout.flush();
    std::fflush(stdout);
    std::_Exit(0);
}

}  // namespace whlah
