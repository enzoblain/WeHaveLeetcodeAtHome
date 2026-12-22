"""Check the normalized format: the schemas, the hand-written examples and their coherence.

JSON Schema validates each file on its own. Whether a test's values match the
signature declared in problem.json spans two files, so `check_tests` does it here.
"""

import copy
import json
import re
from pathlib import Path
from typing import Any

import pytest
from jsonschema import Draft202012Validator

SCHEMA_DIR = Path(__file__).resolve().parent.parent
EXAMPLES_DIR = SCHEMA_DIR / "examples"
EXAMPLES = sorted(path.name for path in EXAMPLES_DIR.iterdir() if path.is_dir())
LIST_TYPE = re.compile(r"^list<(.+)>$")


def load(path: Path) -> Any:
    """Return the parsed JSON document at `path`."""
    return json.loads(path.read_text())


def validator(name: str) -> Draft202012Validator:
    """Return a validator for the schema file `name` (problem or tests)."""
    return Draft202012Validator(load(SCHEMA_DIR / f"{name}.schema.json"))


def is_int(value: Any) -> bool:
    """Tell whether `value` is a JSON integer (Python's bool is an int subclass)."""
    return isinstance(value, int) and not isinstance(value, bool)


def conforms(value: Any, type_name: str) -> bool:
    """Tell whether a JSON `value` encodes a value of the neutral type `type_name`."""
    if match := LIST_TYPE.match(type_name):
        return isinstance(value, list) and all(conforms(item, match[1]) for item in value)
    if type_name == "int":
        return is_int(value)
    if type_name == "float":
        return is_int(value) or isinstance(value, float)
    if type_name == "bool":
        return isinstance(value, bool)
    if type_name == "string":
        return isinstance(value, str)
    if type_name == "ListNode":
        return isinstance(value, list) and all(is_int(item) for item in value)
    if type_name == "TreeNode":
        # Level order with null gaps; LeetCode never writes a null root or trailing nulls.
        return (
            isinstance(value, list)
            and all(item is None or is_int(item) for item in value)
            and (not value or (value[0] is not None and value[-1] is not None))
        )
    raise ValueError(f"unknown type {type_name}")


def check_arguments(values: dict[str, Any] | list[Any], params: list[dict[str, str]]) -> None:
    """Assert that call arguments, by name or by position, match the declared parameters."""
    if isinstance(values, dict):
        assert sorted(values) == sorted(param["name"] for param in params)
        values = [values[param["name"]] for param in params]
    assert len(values) == len(params)
    for value, param in zip(values, params, strict=True):
        assert conforms(value, param["type"]), f"{param['name']}={value!r} is not {param['type']}"


def check_result(value: Any, returns: str) -> None:
    """Assert that an expected result matches a return type (null for void)."""
    if returns == "void":
        assert value is None
    else:
        assert conforms(value, returns), f"{value!r} is not {returns}"


def check_tests(problem: dict[str, Any], tests: dict[str, Any]) -> None:
    """Assert that every test of `tests` matches the signature of `problem`."""
    signature = problem["signature"]
    assert tests["problemId"] == problem["id"]
    assert tests["kind"] == signature["kind"]
    for test in tests["tests"]:
        if signature["kind"] == "function":
            check_arguments(test["input"], signature["params"])
            if "mutates" in signature:
                (mutated,) = (p for p in signature["params"] if p["name"] == signature["mutates"])
                check_result(test["output"], mutated["type"])
            else:
                check_result(test["output"], signature["returns"])
            continue
        operations, arguments = test["input"]["operations"], test["input"]["arguments"]
        assert len(operations) == len(arguments) == len(test["output"])
        assert operations[0] == signature["className"]
        check_arguments(arguments[0], signature["constructor"]["params"])
        assert test["output"][0] is None
        methods = {method["name"]: method for method in signature["methods"]}
        assert signature["className"] not in operations[1:]
        for name, args, output in zip(
            operations[1:], arguments[1:], test["output"][1:], strict=True
        ):
            check_arguments(args, methods[name]["params"])
            check_result(output, methods[name]["returns"])


@pytest.mark.parametrize("name", ["problem", "tests"])
def test_schema_is_valid_draft_2020_12(name: str) -> None:
    """Each schema is itself a valid JSON Schema."""
    Draft202012Validator.check_schema(load(SCHEMA_DIR / f"{name}.schema.json"))


def test_required_examples_exist() -> None:
    """The three examples cover a plain function, a linked list and a design problem."""
    assert EXAMPLES == ["0001-two-sum", "0146-lru-cache", "0206-reverse-linked-list"]


@pytest.mark.parametrize("example", EXAMPLES)
def test_example_validates(example: str) -> None:
    """Each example validates against both schemas and its tests match its signature."""
    problem = load(EXAMPLES_DIR / example / "problem.json")
    tests = load(EXAMPLES_DIR / example / "tests.json")
    validator("problem").validate(problem)
    validator("tests").validate(tests)
    assert example == f"{problem['id']:04d}-{problem['slug']}"
    check_tests(problem, tests)


def two_sum() -> dict[str, Any]:
    """Return a fresh copy of the Two Sum problem.json, to break in negative tests."""
    return copy.deepcopy(load(EXAMPLES_DIR / "0001-two-sum" / "problem.json"))


def lru_cache_tests() -> dict[str, Any]:
    """Return a fresh copy of the LRU Cache tests.json, to break in negative tests."""
    return copy.deepcopy(load(EXAMPLES_DIR / "0146-lru-cache" / "tests.json"))


def set_param_type(type_name: str):
    """Return a mutation giving Two Sum's first parameter the type `type_name`."""
    return lambda doc: doc["signature"]["params"][0].update(type=type_name)


BAD_PROBLEMS = {
    "unknown type": set_param_type("map<int>"),
    "unbalanced list": set_param_type("list<int"),
    "list nested four levels": set_param_type("list<list<list<list<int>>>>"),
    "void parameter": set_param_type("void"),
    "void return without mutates": lambda doc: doc["signature"].update(returns="void"),
    "mutates with a return value": lambda doc: doc["signature"].update(mutates="nums"),
    "unknown comparison": lambda doc: doc.update(comparison={"mode": "fuzzy"}),
    "unordered without levels": lambda doc: doc.update(comparison={"mode": "unordered"}),
    "two ordered levels": lambda doc: doc.update(
        comparison={"mode": "unordered", "levels": 1, "ordered": 2}
    ),
    "float without tolerance": lambda doc: doc.update(comparison={"mode": "float"}),
    "zero time limit": lambda doc: doc["limits"].update(timeMs=0),
    "unknown difficulty": lambda doc: doc.update(difficulty="Easy"),
    "unknown field": lambda doc: doc.update(statement="Given an array..."),
    "missing signature": lambda doc: doc.pop("signature"),
    "design without methods": lambda doc: doc.update(
        signature={"kind": "design", "className": "LRUCache", "constructor": {"params": []}}
    ),
}


@pytest.mark.parametrize("mutation", BAD_PROBLEMS.values(), ids=BAD_PROBLEMS.keys())
def test_invalid_problem_is_rejected(mutation) -> None:
    """The problem schema rejects malformed documents."""
    problem = two_sum()
    mutation(problem)
    assert not validator("problem").is_valid(problem)


BAD_TESTS = {
    "function input in a design problem": lambda doc: doc["tests"][0].update(input={"key": 1}),
    "design output not a list": lambda doc: doc["tests"][0].update(output=1),
    "missing output": lambda doc: doc["tests"][0].pop("output"),
    "no tests": lambda doc: doc.update(tests=[]),
    "non-boolean official flag": lambda doc: doc["tests"][0].update(official="yes"),
}


@pytest.mark.parametrize("mutation", BAD_TESTS.values(), ids=BAD_TESTS.keys())
def test_invalid_tests_are_rejected(mutation) -> None:
    """The tests schema rejects malformed documents."""
    tests = lru_cache_tests()
    mutation(tests)
    assert not validator("tests").is_valid(tests)


def test_tests_not_matching_the_signature_are_caught() -> None:
    """A schema-valid test whose values break the signature fails the coherence check."""
    problem = two_sum()
    tests = load(EXAMPLES_DIR / "0001-two-sum" / "tests.json")
    tests["tests"][0]["output"] = ["0", "1"]
    validator("tests").validate(tests)
    with pytest.raises(AssertionError):
        check_tests(problem, tests)
