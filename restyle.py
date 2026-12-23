#!/usr/bin/env python3
"""Space and indent the templates' Go, Rust, JavaScript and Python one way, and
indent their HTML, CSS and shell scripts.

    f( a , b )        a space inside every bracket and on both sides of a comma
    rows[ 0 ]         the same for subscripts
    { "a": 1 }        and for literals
    f()  []  {}       an empty pair stays closed
    #[derive( A )]    a Rust attribute's own brackets stay closed
    map[string]int    a Go type's brackets stay as written

A comma at the end of a line has no space before it, except in Python, which
python-webserver/scripts/restyle.py spaces.

Every level of indentation is one tab, which .editorconfig shows 5 wide. A level
written as 2, 4 or 5 spaces becomes one, so new code can be written either way; a
line lined up under something further right keeps its distance, in spaces after
the tabs, from the line it belongs to.

Only the spaces between two tokens on one line, and at the start of a line,
change. Line breaks, comments, strings, template literals and regular
expressions are never touched, except that the lines of a docstring or a block
comment move together with its first line. Every file's tokens are compared
before and after, and a file whose tokens differ is left as it was and
reported. HTML and CSS are only indented, because a space between two tags
shows on the page, and so are shell scripts, where a space separates words; what
bash makes of a script is compared before and after.

gitPushUpdate.sh runs this before each commit.

Usage:
    python3 restyle.py [PATH...]          rewrite files (default: the templates)
    python3 restyle.py --check [PATH...]  list files that are not spaced, exit 1 if any
"""
from __future__ import annotations

import argparse
import ast
import importlib.util
import inspect
import io
import re
import subprocess
import sys
import tokenize
from concurrent.futures import ProcessPoolExecutor
from functools import cache
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DEFAULT_PATHS = [
    ROOT / "go-webserver/assets/template",
    ROOT / "rust-webserver/assets/template",
    ROOT / "python-webserver/assets/template",
    ROOT / "webserver-frontend/template/static",
]
SKIP_FOLDERS = {"target", "vendor", "node_modules", ".venv", "__pycache__", "testdata"}
# Only indented. What a match covers moves with its first line, or, when it is
# preformatted text, stays as it is.
MARKUP = {
    ".html": re.compile(r"(?P<comment><!--.*?-->)|<(?P<tag>pre|textarea)\b.*?</(?P=tag)>", re.DOTALL),
    ".css": re.compile(r"(?P<comment>/\*.*?\*/)", re.DOTALL),
}
OPEN = {"(": ")", "[": "]", "{": "}"}
CLOSE = set(OPEN.values())

TAB = 5  # how wide a tab counts when lines are compared
LEVELS = {2: 1, 4: 1, 5: 1, 8: 2, 10: 2}  # columns further in: levels

Token = tuple[str, str]  # kind, text

COMMON = r"(?P<space>[ \t]+)|(?P<newline>\r?\n)|(?P<line>//[^\n]*)"
CHARACTER = r"'(?:\\(?:u\{[^}]*\}|.)[^'\n]*|[^\\'\n])'"
STRING = r'"(?:\\.|[^"\\])*"'
WORD_OP = r"(?P<word>[^\W]+)|(?P<op>.)"
PATTERNS = {
    ".go": rf"{COMMON}|(?P<string>{STRING}|`[^`]*`|{CHARACTER})|(?P<block>/\*.*?\*/)|{WORD_OP}",
    ".rs": rf"{COMMON}|(?P<string>\b(?:b|c|br|cr|r)(?P<hashes>\#*)\"(?<=r\"|\#\").*?\"(?P=hashes)|(?:\b[bc])?{STRING}|(?:\bb)?{CHARACTER})"
           rf"|(?P<life>'\w+)|{WORD_OP}",
    ".js": rf"{COMMON}|(?P<string>{STRING}|'(?:\\.|[^'\\])*')|(?P<block>/\*.*?\*/)|(?P<word>[\w$]+)|(?P<op>.)",
}
LEXERS = {suffix: re.compile(pattern, re.DOTALL) for suffix, pattern in PATTERNS.items()}
JS_REGEX = re.compile(r"/(?:\\.|\[(?:\\.|[^\]\\\n])*\]|[^/\\\[\n])+/\w*")
JS_BEFORE_REGEX = {"return", "typeof", "case", "in", "of", "delete", "void", "throw", "else", "do"}


class Unreadable(ValueError):
    pass


def rust_block_end(source: str, start: int) -> int:
    """Rust's block comments nest."""
    depth = 0
    for mark in re.compile(r"/\*|\*/").finditer(source, start):
        depth += 1 if mark.group() == "/*" else -1
        if depth == 0:
            return mark.end()
    raise Unreadable("a block comment is never closed")


def template_end(source: str, start: int) -> int:
    """The end of a JavaScript template literal, with whatever is in its ${}."""
    at = start + 1
    while at < len(source):
        if source[at] == "\\":
            at += 2
        elif source[at] == "`":
            return at + 1
        elif source.startswith("${", at):
            depth, at = 1, at + 2
            before: Token = ("op", "{")
            while depth:
                kind, text = before = next_token(source, at, ".js", before)
                depth += (text == "{") - (text == "}") if kind == "op" else 0
                at += len(text)
        else:
            at += 1
    raise Unreadable("a template literal is never closed")


def next_token(source: str, at: int, suffix: str, before: Token) -> Token:
    """The token at a position. before is the last one that was not a space or
    a comment: in JavaScript it decides whether / divides or opens a regex."""
    if at >= len(source):
        raise Unreadable("the file ends inside something")
    if suffix == ".rs" and source.startswith("/*", at):
        return "block", source[at:rust_block_end(source, at)]
    if suffix == ".js":
        if source[at] == "`":
            return "string", source[at:template_end(source, at)]
        if source[at] == "/" and source[at + 1:at + 2] not in ("/", "*"):
            kind, text = before
            divides = text not in JS_BEFORE_REGEX if kind == "word" else kind == "string" or text in (")", "]", "}")
            found = None if divides else JS_REGEX.match(source, at)
            if found:
                return "string", found.group()
    found = LEXERS[suffix].match(source, at)
    kind = next(name for name in ("space", "newline", "line", "block", "string", "life", "word", "op") if found.groupdict().get(name) is not None)
    if kind == "op" and found.group() in "\"'`" and suffix != ".rs":
        raise Unreadable(f"a string is never closed, at offset {at}")
    return kind, found.group()


def lex(source: str, suffix: str) -> list[Token]:
    tokens: list[Token] = []
    at, before = 0, ("newline", "")
    while at < len(source):
        token = next_token(source, at, suffix, before)
        tokens.append(token)
        at += len(token[1])
        if token[0] not in ("space", "newline", "line", "block"):
            before = token
    return tokens


def kept_brackets(tokens: list[Token], suffix: str) -> set[int]:
    """The brackets whose inside is not spaced here: a Go type's ([]byte,
    map[string]int, [][2]string) and the outer pair of a Rust attribute. A file
    with feature markers can hold two versions of one line, so brackets may not
    pair up; one that does not is spaced like any other."""
    kept: set[int] = set()
    types: set[int] = set()  # where a kept pair closes: [2] after [] is a type too
    stack: list[tuple[int, bool]] = []
    for index, (kind, text) in enumerate(tokens):
        if kind != "op":
            continue
        if text in OPEN:
            kind_before, before = tokens[index - 1] if index else ("newline", "")
            keep = False
            if text == "[" and suffix == ".rs":
                keep = before == "#" or (before == "!" and index > 1 and tokens[index - 2][1] == "#")
            elif text == "[" and suffix == ".go":
                keep = before == "map" or index - 1 in types or not (kind_before in ("word", "string") or before in (")", "]", "}"))
            stack.append((index, keep))
        elif text in CLOSE:
            if not stack or OPEN[tokens[stack[-1][0]][1]] != text:
                continue
            start, keep = stack.pop()
            if keep:
                kept |= {start, index}
                types.add(index)
    return kept


def restyle(source: str, suffix: str) -> str:
    tokens = lex(source, suffix)
    kept = kept_brackets(tokens, suffix)
    solid = [index for index, token in enumerate(tokens) if token[0] != "space"]
    out = [tokens[0][1]] if tokens and tokens[0][0] == "space" else []
    for place, index in enumerate(solid):
        kind, text = tokens[index]
        out.append(text)
        if place + 1 == len(solid):
            out += [token[1] for token in tokens[index + 1:]]
            break
        following = solid[place + 1]
        gap = "".join(token[1] for token in tokens[index + 1:following])
        next_kind, next_text = tokens[following]
        if kind != "newline" and next_kind not in ("newline", "line", "block"):
            before = text if kind == "op" else ""
            after = next_text if next_kind == "op" else ""
            last = place + 2 == len(solid) or tokens[solid[place + 2]][0] in ("newline", "line", "block")
            if before in OPEN and OPEN[before] == after:
                gap = ""
            elif index in kept and before in OPEN or following in kept and after in CLOSE:
                pass
            elif before in OPEN or after in CLOSE or before == ",":
                gap = " "
            elif after == "," and not last:
                gap = " "
            elif after == ",":
                gap = ""
        out.append(gap)
    return "".join(out)


def same_tokens(before: str, after: str, suffix: str) -> bool:
    def stream(text: str) -> list[Token]:
        return [(kind, re.sub(r"\n[ \t]+", "\n", part) if kind == "block" else part)
                for kind, part in lex(text, suffix) if kind != "space"]
    return stream(before) == stream(after)


def inner_lines(source: str, suffix: str) -> tuple[set[int], dict[int, int]]:
    """The lines (from 0) that begin inside something longer than a line: those
    of strings, which stay as they are, and those of docstrings and block
    comments, each with the line its first one is on, which move with it."""
    strings: set[int] = set()
    follow: dict[int, int] = {}
    if suffix == ".py":
        opened: list[int] = []
        tokens = list(tokenize.generate_tokens(io.StringIO(source).readline))
        layout = (tokenize.NEWLINE, tokenize.NL, tokenize.INDENT, tokenize.DEDENT, tokenize.COMMENT)
        for index, token in enumerate(tokens):
            name = tokenize.tok_name[token.type]
            first, last = token.start[0] - 1, token.end[0] - 1
            if name in ("FSTRING_START", "TSTRING_START"):
                opened.append(first)
            elif name in ("FSTRING_END", "TSTRING_END"):
                strings |= set(range(opened.pop() + 1, last + 1))
            elif token.type == tokenize.STRING and last > first:
                alone = (index == 0 or tokens[index - 1].type in layout) and tokens[index + 1].type in layout
                if alone and docstring_indent(token.string):
                    follow.update({line: first for line in range(first + 1, last + 1)})
                else:
                    strings |= set(range(first + 1, last + 1))
        return strings, follow
    if suffix == ".sh":
        return shell_strings(source), follow
    if suffix in MARKUP:
        for found in MARKUP[suffix].finditer(source):
            first = source.count("\n", 0, found.start())
            inside = range(first + 1, first + found.group().count("\n") + 1)
            if found.group("comment"):
                follow.update({line: first for line in inside})
            else:
                strings |= set(inside)
        return strings, follow
    line = 0
    for kind, text in lex(source, suffix):
        count = text.count("\n")
        if kind == "string" and count:
            strings |= set(range(line + 1, line + count + 1))
        elif kind == "block" and count:
            follow.update({each: line for each in range(line + 1, line + count + 1)})
        line += count
    return strings, follow


def docstring_indent(text: str) -> bool:
    """Whether a string can be moved like a docstring: triple quoted, no escapes
    at a line's end that would join two lines."""
    return text.endswith(('"""', "'''")) and "\\\n" not in text


def shell_strings(source: str) -> set[int]:
    """The lines (from 0) of a shell script that begin inside quotes or a here
    document. shell_meaning() catches what this simple reading gets wrong."""
    inside: set[int] = set()
    quote = ""
    waiting: list[tuple[str, bool]] = []  # here documents: the word that ends each, and whether tabs before it count
    for number, line in enumerate(source.split("\n")):
        if waiting and not quote:
            inside.add(number)
            word, tabs = waiting[0]
            if (line.lstrip("\t") if tabs else line) == word:
                waiting.pop(0)
            continue
        if quote:
            inside.add(number)
        at = 0
        while at < len(line):
            char = line[at]
            if char == "\\" and quote != "'":
                at += 2
                continue
            if quote:
                quote = "" if char == quote else quote
            elif char in "'\"":
                quote = char
            elif char == "#" and (at == 0 or line[at - 1] in " \t;"):
                break
            elif line.startswith("<<<", at):
                at += 3
                continue
            elif found := re.compile(r"<<(-?)[ \t]*(['\"]?)(\w+)\2").match(line, at):
                waiting.append((found[3], bool(found[1])))
                at = found.end()
                continue
            at += 1
    return inside


def shell_meaning(source: str) -> str:
    """The script as bash itself prints it once read; nothing is run."""
    script = "restyled() {\n" + source + "\n}\ndeclare -f restyled\n"
    answer = subprocess.run(["bash", "--norc", "--noprofile"], input=script, capture_output=True, text=True)
    if answer.returncode or answer.stderr:
        raise Unreadable("bash can't read it: " + answer.stderr.strip()[:200])
    return answer.stdout


def width(space: str) -> int:
    return len(space.replace("\t", " " * TAB))


def reindent(source: str, suffix: str) -> str:
    """Give every level one tab. A line further in than the one it belongs to by
    a tab, or by 2, 4 or 5 spaces, is one level in; by 8 or 10, two."""
    strings, follow = inner_lines(source, suffix)
    lines = source.split("\n")
    moved: dict[int, tuple[str, str]] = {}
    # Each open level: its width as written, the tabs and spaces it gets, and,
    # for a line that is only lined up, the space it was written with.
    above = [(0, 0, 0, "")]
    for number, line in enumerate(lines):
        body = line.lstrip(" \t")
        if number in strings or number in follow or not body.strip():
            continue
        space = line[:len(line) - len(body)]
        written = width(space)
        while above[-1][0] > written or not space.startswith(above[-1][3]):
            above.pop()
        before, tabs, spaces, _ = above[-1]
        if before < written:
            step = written - before
            if step in LEVELS:
                above.append((written, tabs + LEVELS[step], spaces, ""))
            else:
                above.append((written, tabs, spaces + step, space))
        moved[number] = (space, "\t" * above[-1][1] + " " * above[-1][2])
        lines[number] = moved[number][1] + body
    for number, first in follow.items():
        line = lines[number]
        body = line.lstrip(" \t")
        if not body.strip() or first not in moved:
            continue
        old, new = moved[first]
        space = line[:len(line) - len(body)]
        further = width(space) - width(old)
        if space.startswith(old):
            lines[number] = new + space[len(old):] + body
        elif further >= 0:
            lines[number] = new + " " * further + body
        else:
            tabs, spaces = divmod(max(0, width(new) + further), TAB)
            lines[number] = "\t" * tabs + " " * spaces + body
    return "\n".join(lines)


def python_meaning(source: str) -> str:
    """The parsed code, with each docstring's own indentation left out."""
    try:
        tree = ast.parse(source)
    except SyntaxError:
        # Two versions of one line between feature markers: compare the tokens
        # and where each block opens and closes instead.
        return repr([(token.type, "" if token.type == tokenize.INDENT else re.sub(r"\n[ \t]+", "\n", token.string))
                     for token in tokenize.generate_tokens(io.StringIO(source).readline) if token.type != tokenize.NL])
    for node in ast.walk(tree):
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant) and isinstance(node.value.value, str):
            node.value.value = inspect.cleandoc(node.value.value)
    return ast.dump(tree)


@cache
def python_restyler():
    path = ROOT / "python-webserver/scripts/restyle.py"
    spec = importlib.util.spec_from_file_location("python_restyle", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def files_in(paths: list[Path]) -> list[Path]:
    found: list[Path] = []
    for path in paths:
        if not path.exists():
            sys.exit(f"{path}: no such file or folder")
        inside = sorted(path.rglob("*")) if path.is_dir() else [path]
        found += [each for each in inside if each.is_file() and each.suffix in (*LEXERS, *MARKUP, ".py", ".sh")
                  and not SKIP_FOLDERS & set(each.relative_to(path).parts)]
    return found


def restyle_file(path: Path, check: bool) -> tuple[bool, str]:
    """Space and indent one file: whether it changes, and what went wrong."""
    before = path.read_bytes().decode("utf-8")
    try:
        if path.suffix == ".py":
            after = reindent(python_restyler().restyle(before), path.suffix)
            same = after == before or python_meaning(before) == python_meaning(after)
        elif path.suffix == ".sh":
            after = reindent(before, path.suffix)
            same = after == before or shell_meaning(before) == shell_meaning(after)
        elif path.suffix in MARKUP:
            after = reindent(before, path.suffix)
            same = [line.strip(" \t") for line in before.split("\n")] == [line.strip(" \t") for line in after.split("\n")]
        else:
            after = reindent(restyle(before, path.suffix), path.suffix)
            same = after == before or same_tokens(before, after, path.suffix)
    except (Unreadable, tokenize.TokenError, SyntaxError) as error:
        return False, f"{path}: {error}; left as it was"
    if after == before:
        return False, ""
    if not same:
        return False, f"{path}: restyling it would change its tokens; left as it was"
    if not check:
        path.write_bytes(after.encode("utf-8"))
    return True, ""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("paths", nargs="*", type=Path)
    parser.add_argument("--check", action="store_true", help="change nothing; list the files that would change")
    arguments = parser.parse_args()
    paths = files_in(arguments.paths or DEFAULT_PATHS)
    with ProcessPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(restyle_file, paths, [arguments.check] * len(paths), chunksize=8))
    changed = [str(path) for path, (differs, _) in zip(paths, results) if differs]
    failed = [problem for _, problem in results if problem]
    for line in failed:
        print(line, file=sys.stderr)
    if arguments.check:
        if changed:
            print("\n".join(changed))
        return 1 if changed or failed else 0
    print(f"restyled {len(changed)} file(s)")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
