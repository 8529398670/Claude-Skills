#!/usr/bin/env python3
"""Space the templates' Go, Rust, JavaScript and Python one way.

    f( a , b )        a space inside every bracket and on both sides of a comma
    rows[ 0 ]         the same for subscripts
    { "a": 1 }        and for literals
    f()  []  {}       an empty pair stays closed
    #[derive( A )]    a Rust attribute's own brackets stay closed
    map[string]int    a Go type's brackets stay as written

A comma at the end of a line has no space before it, except in Python, which
python-webserver/scripts/restyle.py spaces.

Only the spaces between two tokens on one line change. Indentation, line
breaks, comments, strings, template literals and regular expressions are never
touched. Every file's tokens are compared before and after, and a file whose
tokens differ is left as it was and reported.

gitPushUpdate.sh runs this before each commit.

Usage:
    python3 restyle.py [PATH...]          rewrite files (default: the templates)
    python3 restyle.py --check [PATH...]  list files that are not spaced, exit 1 if any
"""
from __future__ import annotations

import argparse
import importlib.util
import re
import sys
import tokenize
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DEFAULT_PATHS = [
    ROOT / "go-webserver/assets/template",
    ROOT / "rust-webserver/assets/template",
    ROOT / "python-webserver/assets/template",
    ROOT / "webserver-frontend/template/static/js",
]
SKIP_FOLDERS = {"target", "vendor", "node_modules", ".venv", "__pycache__", "testdata"}
OPEN = {"(": ")", "[": "]", "{": "}"}
CLOSE = set(OPEN.values())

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
        return [token for token in lex(text, suffix) if token[0] != "space"]
    return stream(before) == stream(after)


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
        found += [each for each in inside if each.is_file() and (each.suffix in LEXERS or each.suffix == ".py")
                  and not SKIP_FOLDERS & set(each.relative_to(path).parts)]
    return found


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("paths", nargs="*", type=Path)
    parser.add_argument("--check", action="store_true", help="change nothing; list the files that would change")
    arguments = parser.parse_args()
    python = python_restyler()
    unspaced, failed = [], []
    for path in files_in(arguments.paths or DEFAULT_PATHS):
        before = path.read_bytes().decode("utf-8")
        try:
            if path.suffix == ".py":
                after = python.restyle(before)
                same = after == before or python.same_tokens(before, after)
            else:
                after = restyle(before, path.suffix)
                same = after == before or same_tokens(before, after, path.suffix)
        except (Unreadable, tokenize.TokenError, SyntaxError) as error:
            failed.append(f"{path}: {error}; left as it was")
            continue
        if after == before:
            continue
        if not same:
            failed.append(f"{path}: spacing it would change its tokens; left as it was")
            continue
        unspaced.append(str(path))
        if not arguments.check:
            path.write_bytes(after.encode("utf-8"))
    for line in failed:
        print(line, file=sys.stderr)
    if arguments.check:
        print("\n".join(unspaced))
        return 1 if unspaced or failed else 0
    print(f"restyled {len(unspaced)} file(s)")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
