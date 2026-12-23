"""Design problems built from a doocs README (made-up problems, no real statement)."""

import json
from pathlib import Path

from whlah_pipeline.build import build
from whlah_pipeline.comparison import REVIEWED
from whlah_pipeline.design import (
    candidates,
    convert,
    examples,
    is_design,
    max_calls,
    parse,
    ranges,
    signature,
)
from whlah_pipeline.doocs import python_solutions

STACK = """class BoundedStack:
    def __init__(self, capacity: int):
        self.capacity = capacity
        self.items = []

    def push(self, x: int) -> None:
        if len(self.items) < self.capacity:
            self.items.append(x)

    def pop(self) -> int:
        return self.items.pop()

    def size(self) -> int:
        return len(self.items)


# Your BoundedStack object will be instantiated and called as such:
# obj = BoundedStack(capacity)
# obj.push(x)
# param_2 = obj.pop()
# param_3 = obj.size()
"""
# Same answers, written differently: a second trusted solution.
STACK_TOO = STACK.replace(
    "return self.items.pop()", "x = self.items[-1]\n        del self.items[-1]\n        return x"
)
# Pops from the bottom: it fails the example and is not trusted.
QUEUE = STACK.replace("self.items.pop()", "self.items.pop(0)")


def readme(*solutions: str, number: int = 9001, example: str | None = None) -> str:
    example = example or (
        "[&quot;BoundedStack&quot;, &quot;push&quot;, &quot;push&quot;, &quot;pop&quot;, "
        "&quot;size&quot;]\n[[2], [1], [2], [null], []]\n<strong>Output</strong>\n"
        "[null, null, null, 2, 1]"
    )
    tabs = "".join(f"#### Python3\n\n```python\n{code}```\n\n" for code in solutions)
    return (
        "---\ncomments: true\ndifficulty: Medium\ntags:\n    - Stack\n    - Design\n---\n\n"
        f"# [{number}. Bounded Stack](https://leetcode.com/problems/bounded-stack)\n\n"
        "## Description\n\n<!-- description:start -->\n\n<p>Implement a bounded stack.</p>\n"
        f"<pre>\n<strong>Input</strong>\n{example}\n</pre>\n"
        "<p><strong>Constraints:</strong></p>\n<ul>\n"
        "\t<li><code>1 &lt;= capacity &lt;= 3</code></li>\n"
        "\t<li><code>0 &lt;= x &lt;= 10<sup>4</sup></code></li>\n"
        "\t<li>At most <code>40</code> calls will be made to <code>push</code>.</li>\n"
        "</ul>\n\n<!-- description:end -->\n\n## Solutions\n\n<!-- tabs:start -->\n\n"
        f"{tabs}<!-- tabs:end -->\n"
    )


def test_a_readme_gives_metadata_signature_and_examples():
    text = readme(STACK)
    assert is_design(text)
    assert not is_design("#### Python3\n\n```python\nclass Solution:\n    pass\n```\n")
    design = parse(text)
    assert (design.id, design.slug, design.title, design.difficulty) == (
        9001,
        "bounded-stack",
        "Bounded Stack",
        "medium",
    )
    assert design.tags == ["Stack", "Design"]
    assert "0 <= x <= 10^4" in design.statement
    sig = signature(text, python_solutions(text))
    assert sig == {
        "kind": "design",
        "className": "BoundedStack",
        "constructor": {"params": [{"name": "capacity", "type": "int"}]},
        "methods": [
            {"name": "push", "params": [{"name": "x", "type": "int"}], "returns": "void"},
            {"name": "pop", "params": [], "returns": "int"},
            {"name": "size", "params": [], "returns": "int"},
        ],
    }
    # `[null]` stands for no argument at all.
    assert examples(design.statement, sig) == [
        {
            "input": {
                "operations": ["BoundedStack", "push", "push", "pop", "size"],
                "arguments": [[2], [1], [2], [], []],
            },
            "output": [None, None, None, 2, 1],
            "official": True,
        }
    ]


def test_constraint_ranges_and_call_bound_are_read():
    statement = parse(readme(STACK)).statement
    assert ranges(statement) == {"capacity": (1, 3), "x": (0, 10_000)}
    assert max_calls(statement) == 40
    assert ranges("-2^31 <= val <= 2^31 - 1, 1 <= word.length < 5")["word.length"] == (1, 4)


def test_generated_calls_stay_within_the_ranges_and_the_call_bound():
    text = readme(STACK)
    statement = parse(text).statement
    sig = signature(text, [STACK])
    generated = candidates(sig, statement, examples(statement, sig), 1)
    assert generated
    for test in generated:
        assert test["operations"][0] == "BoundedStack"
        assert len(test["operations"]) - 1 < 40
        assert 1 <= test["arguments"][0][0] <= 3
        for op, args in zip(test["operations"][1:], test["arguments"][1:], strict=True):
            assert all(0 <= a <= 10_000 for a in args) and len(args) == (op == "push")


def test_only_the_calls_the_trusted_solutions_agree_on_are_kept():
    outcome = convert(readme(STACK, STACK_TOO, QUEUE), [STACK, STACK_TOO, QUEUE], 1)
    assert outcome.reason is None
    assert (outcome.found, outcome.trusted) == (3, 2)
    assert outcome.generated > 5
    tests = outcome.tests["tests"]
    assert tests[0]["official"] and outcome.tests["kind"] == "design"
    for test in tests[1:]:
        # Replaying the kept calls on a fresh stack gives the expected outputs: a pop on an
        # empty stack (a crash) was left out.
        items, capacity = [], test["input"]["arguments"][0][0]
        for op, args, out in zip(
            test["input"]["operations"][1:],
            test["input"]["arguments"][1:],
            test["output"][1:],
            strict=True,
        ):
            if op == "push":
                items += args[: len(items) < capacity]
                assert out is None
            elif op == "pop":
                assert items and out == items.pop()
            else:
                assert out == len(items)
    assert outcome.problem["comparison"] == {"mode": "exact"}
    assert outcome.problem["limits"]["timeMs"] >= 1000


def test_problems_left_out_say_why():
    untrusted = convert(readme(QUEUE), [QUEUE], 1)
    assert "no doocs solution reproduces the official examples" in untrusted.reason
    no_example = convert(readme(STACK, example="see the figure"), [STACK], 1)
    assert no_example.reason == "design problem: no example in the operations format"
    untyped = STACK.replace("x: int", "x")
    assert "parameter x of push has no annotation" in convert(readme(untyped), [untyped], 1).reason


def test_a_problem_with_random_answers_is_left_out_even_when_a_solution_is_lucky():
    page = readme(STACK).replace("a bounded stack.", "a stack that pops a random element.")
    assert convert(page, [STACK], 1).reason == "design problem: the answers are random"


def test_build_adds_the_design_problems_the_dataset_lacks(tmp_path: Path):
    source = tmp_path / "source"
    source.mkdir()
    for split in ("train", "test"):
        (source / f"LeetCodeDataset-{split}.jsonl").write_text("", encoding="utf-8")
    pages = [
        (9001, readme(STACK, STACK_TOO)),
        (9002, readme(QUEUE, number=9002)),
        (9003, "no design here"),
    ]
    report = build(source, tmp_path / "out", solutions=lambda _: [], readmes=pages)
    assert report.converted == 1
    index = json.loads((tmp_path / "out/index.json").read_text())
    assert [p["folder"] for p in index["problems"]] == ["9001-bounded-stack"]
    folder = tmp_path / "out/problems/9001-bounded-stack"
    assert json.loads((folder / "problem.json").read_text())["signature"]["kind"] == "design"
    assert "Implement a bounded stack." in (folder / "README.md").read_text()
    written = json.loads((tmp_path / "out/report.json").read_text())
    assert written["design"]["converted"] == 1
    assert [(p["id"], p["reason"][:30]) for p in written["unconvertible"]] == [
        (9002, "design problem: no doocs solut")
    ]


def test_a_reviewed_design_problem_keeps_its_decided_mode(monkeypatch):
    # 379's get() hands out any free number, so its decision lives in REVIEWED, not in design.py.
    checker = {"mode": "checker", "checker": "bounded-stack"}
    monkeypatch.setitem(REVIEWED, "bounded-stack", (checker, "any answer"))
    assert convert(readme(STACK), [STACK], 1).problem["comparison"] == checker
    monkeypatch.delitem(REVIEWED, "bounded-stack")
    assert convert(readme(STACK), [STACK], 1).problem["comparison"] == {"mode": "exact"}
