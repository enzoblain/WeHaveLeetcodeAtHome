"""Render the Markdown problem sheet (README.md) read by `whlah show`."""


def _label(name: str) -> str:
    return name.replace("-", " ")


def render_sheet(problem: dict, statement: str) -> str:
    """Return the sheet of one problem: header, then the statement as the dataset gives it.

    The statement already holds the examples and the constraints, so it is kept whole.
    """
    categories = ", ".join(_label(c) for c in problem["categories"]) or "none"
    tags = ", ".join(_label(t) for t in problem["tags"]) or "none"
    return (
        f"# {problem['id']}. {problem['title']}\n\n"
        f"- **Difficulty:** {problem['difficulty'].capitalize()}\n"
        f"- **Categories:** {categories}\n"
        f"- **Tags:** {tags}\n\n"
        f"## Statement\n\n{statement.strip()}\n"
    )
