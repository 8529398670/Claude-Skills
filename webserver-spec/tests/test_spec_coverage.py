"""The spec names everything the templates expose.

Coverage only, not correctness: each route in config/api.json, each key in
config/defaults.yaml, each top-level group in config/language.yaml and each
tool in config/mcp.json, in either template, has to be named in the spec
section that owns it. Standard library only, so it runs anywhere:

    cd ~/.claude/skills/webserver-spec && python3 -B -m unittest discover -s tests
"""
from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

SKILLS = Path(__file__).resolve().parent.parent.parent
SPEC = SKILLS / "webserver-spec" / "spec"
TEMPLATES = {
    "go": SKILLS / "go-webserver" / "assets" / "template",
    "python": SKILLS / "python-webserver" / "assets" / "template",
}
HTTP_METHODS = {"get", "post", "put", "patch", "delete", "head", "options"}


def section(name: str) -> str:
    path = SPEC / name
    return path.read_text(encoding="utf-8") if path.exists() else ""


def routes(template: Path) -> set[str]:
    document = json.loads((template / "config" / "api.json").read_text(encoding="utf-8"))
    found = set()
    for path, operations in document.get("paths", {}).items():
        for method in operations:
            if method in HTTP_METHODS:
                found.add(f"{method.upper()} {path}")
    return found


def tools(template: Path) -> set[str]:
    path = template / "config" / "mcp.json"
    if path.exists() is False:
        return set()
    document = json.loads(path.read_text(encoding="utf-8"))
    return {tool["name"] for tool in document.get("tools", [])}


KEY_LINE = re.compile(r"^(?P<indent> *)(?P<key>[A-Za-z_][A-Za-z0-9_]*):(?P<rest>.*)$")


def leaf_keys(template: Path) -> set[str]:
    """Dotted paths of every leaf key in defaults.yaml.

    A small indentation reader rather than a YAML library: the file is plain
    nested mappings, and this keeps the check free of dependencies. A key whose
    value is a list or a block counts as a leaf.
    """
    stack: list[tuple[int, str]] = []
    found: set[str] = set()
    lines = (template / "config" / "defaults.yaml").read_text(encoding="utf-8").splitlines()
    for line in lines:
        stripped = line.strip()
        if stripped == "" or stripped.startswith("#") or stripped.startswith("- "):
            continue
        match = KEY_LINE.match(line)
        if match is None:
            continue
        indent = len(match["indent"])
        while stack and stack[-1][0] >= indent:
            stack.pop()
        dotted = ".".join([name for _, name in stack] + [match["key"]])
        value = match["rest"].split(" #", 1)[0].strip()
        if value == "" or value.startswith("#"):
            stack.append((indent, match["key"]))
            found.add(dotted)
        else:
            found.add(dotted)
    # A key that turned out to have children is a mapping, not a leaf.
    parents = {key.rsplit(".", 1)[0] for key in found if "." in key}
    return {key for key in found if key not in parents}


def language_groups(template: Path) -> set[str]:
    text = (template / "config" / "language.yaml").read_text(encoding="utf-8")
    return set(re.findall(r"^([A-Za-z_][A-Za-z0-9_]*):", text, re.MULTILINE))


def missing(names: set[str], text: str, pattern) -> list[str]:
    return sorted(name for name in names if re.search(pattern(name), text) is None)


class SpecCoverage(unittest.TestCase):
    def check(self, what: str, file: str, collect, pattern) -> None:
        text = section(file)
        self.assertNotEqual(text, "", f"spec/{file} is missing")
        for flavour, template in TEMPLATES.items():
            gaps = missing(collect(template), text, pattern)
            with self.subTest(template=flavour):
                self.assertEqual(gaps, [], f"{what} in the {flavour} template not named in spec/{file}")

    def test_routes(self) -> None:
        self.check("routes", "05-http.md", routes, lambda name: re.escape(name) + r"(?![\w/{])")

    def test_mcp_tools(self) -> None:
        self.check("MCP tools", "04-api-keys-mcp.md", tools, lambda name: r"\b" + re.escape(name) + r"\b")

    def test_config_keys(self) -> None:
        self.check("config keys", "09-config.md", leaf_keys, lambda name: r"`" + re.escape(name) + r"`")

    def test_language_groups(self) -> None:
        self.check("language.yaml groups", "10-frontend.md", language_groups,
                   lambda name: r"`" + re.escape(name) + r"[`.]")


if __name__ == "__main__":
    unittest.main()
