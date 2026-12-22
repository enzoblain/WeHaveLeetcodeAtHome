"""Powers restored from the doocs statement."""

from whlah_pipeline.constraints import build_validator
from whlah_pipeline.exponents import restore
from whlah_pipeline.signature import parse_signature

README = """<!-- description:start -->
<p>Intro.</p>
<ul>
	<li><code>2 &lt;= nums.length &lt;= 10<sup>4</sup></code></li>
	<li><code>-10<sup>9</sup> &lt;= nums[i] &lt;= 10<sup>9</sup></code></li>
	<li><code>1 &lt;= k &lt;= 105</code></li>
</ul>
<!-- description:end -->"""

STATEMENT = """Intro.

Constraints:

2 <= nums.length <= 104
-109 <= nums[i] <= 109
1 <= k <= 105
"""


def test_restore_inserts_each_power_and_keeps_real_numbers():
    found = restore(STATEMENT, README)
    assert "2 <= nums.length <= 10^4" in found.statement
    assert "-10^9 <= nums[i] <= 10^9" in found.statement
    assert "1 <= k <= 105" in found.statement
    assert (found.restored, found.confirmed, found.doubtful) == (3, True, [])


def test_restore_without_a_source_changes_nothing_and_reports_the_doubtful_numbers():
    found = restore(STATEMENT, None)
    assert found.statement == STATEMENT
    assert not found.confirmed
    assert found.doubtful == ["104", "-109", "109", "105"]


def test_restore_never_guesses_when_a_power_is_not_found():
    found = restore(STATEMENT.replace("-109 <= nums[i]", "-1 <= nums[i]"), README)
    assert not found.confirmed
    assert "-1 <= nums[i] <= 109" in found.statement
    assert "1 <= k <= 105" in found.statement


def test_restore_accepts_a_statement_that_already_has_the_caret():
    found = restore(STATEMENT.replace("<= 104", "<= 10^4"), README)
    assert found.confirmed
    assert found.statement.count("10^4") == 1


def test_confirmed_statement_is_read_without_guessing_powers():
    signature = parse_signature("class Solution:\n    def f(self, k: int) -> int:\n", "f")
    statement = "Constraints:\n\n1 <= k <= 105\n"
    example = [{"input": {"k": 3}, "output": 1}]
    guessed = build_validator(statement, signature, example)
    literal = build_validator(statement, signature, example, guess_powers=False)
    assert literal.validator.rejection({"k": 106}, 1) is not None
    assert guessed.validator.rejection({"k": 106}, 1) is None
