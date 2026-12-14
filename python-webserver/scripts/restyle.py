#!/usr/bin/env python3
"""Space Python the way the go-webserver template spaces Go.

    f( a , b )        a space inside every bracket and on both sides of a comma
    rows[ 0 ]         the same for subscripts and type parameters
    { "a": 1 }        and for dict and set literals
    f()  []  {}       an empty pair stays closed
    f( a , key=1 )    keyword arguments and defaults keep a tight =

Only the whitespace between two tokens on one line changes, so what the code
means cannot change: every file's token stream is compared before and after,
and a file whose tokens differ is left as it was and reported. Comments,
strings and f-strings (whose insides are left exactly as written) are never
touched, nor is anything at the start or end of a line.

Usage:
    python3 restyle.py PATH...          rewrite .py files (directories are searched)
    python3 restyle.py --check PATH...  list files that are not spaced, exit 1 if any
"""
from __future__ import annotations

import argparse
import io
import sys
import tokenize
from pathlib import Path

OPEN = {"(": ")", "[": "]", "{": "}"}
CLOSE = set(OPEN.values())
# Tokens that open and close a string with code inside it: everything between
# them is kept exactly as written (a space in `{x=}` or `{x:>10}` is output).
STRING_START = {name for name in ("FSTRING_START", "TSTRING_START") if hasattr(tokenize, name)}
STRING_END = {name for name in ("FSTRING_END", "TSTRING_END") if hasattr(tokenize, name)}
SKIP_AFTER = {tokenize.COMMENT, tokenize.NL, tokenize.NEWLINE, tokenize.ENDMARKER}


def gap(previous: tokenize.TokenInfo, current: tokenize.TokenInfo) -> str | None:
    """The whitespace wanted between two tokens on one line, or None to keep it."""
    if current.type in SKIP_AFTER:
        return None
    before, after = previous.string if previous.type == tokenize.OP else "", current.string if current.type == tokenize.OP else ""
    if before in OPEN:
        return "" if OPEN[before] == after else " "
    if after in CLOSE or after == "," or before == ",":
        return " "
    return None


def restyle(source: str) -> str:
    """The source, spaced. Raises tokenize.TokenError or SyntaxError if it does not tokenize."""
    tokens = list(tokenize.generate_tokens(io.StringIO(source).readline))
    lines = source.splitlines(keepends=True)
    edits: dict[int, list[tuple[int, int, str]]] = {}
    depth = 0
    for previous, current in zip(tokens, tokens[1:]):
        if tokenize.tok_name[previous.type] in STRING_START:
            depth += 1
        if tokenize.tok_name[current.type] in STRING_END:
            depth -= 1
            continue
        if depth or previous.end[0] != current.start[0]:
            continue
        wanted = gap(previous, current)
        row, start, end = current.start[0], previous.end[1], current.start[1]
        if wanted is None or lines[row - 1][start:end] == wanted or lines[row - 1][start:end].strip(" "):
            continue
        edits.setdefault(row, []).append((start, end, wanted))
    for row, changes in edits.items():
        line = lines[row - 1]
        for start, end, wanted in sorted(changes, reverse=True):
            line = line[:start] + wanted + line[end:]
        lines[row - 1] = line
    return "".join(lines)


def same_tokens(before: str, after: str) -> bool:
    def stream(text: str) -> list[tuple[int, str]]:
        return [(token.type, token.string) for token in tokenize.generate_tokens(io.StringIO(text).readline)
                if token.type not in (tokenize.NL, tokenize.NEWLINE, tokenize.INDENT, tokenize.DEDENT)]
    return stream(before) == stream(after)


def python_files(paths: list[str]) -> list[Path]:
    found: list[Path] = []
    for name in paths:
        path = Path(name)
        found += sorted(path.rglob("*.py")) if path.is_dir() else [path]
    return [path for path in found if "__pycache__" not in path.parts]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("paths", nargs="+")
    parser.add_argument("--check", action="store_true", help="change nothing; list the files that would change")
    arguments = parser.parse_args()
    unspaced, failed = [], []
    for path in python_files(arguments.paths):
        before = path.read_text(encoding="utf-8")
        try:
            after = restyle(before)
        except (tokenize.TokenError, SyntaxError) as error:
            failed.append(f"{path}: {error}")
            continue
        if after == before:
            continue
        if not same_tokens(before, after):
            failed.append(f"{path}: restyling would change its tokens; left as it was")
            continue
        unspaced.append(str(path))
        if not arguments.check:
            path.write_text(after, encoding="utf-8")
    for line in failed:
        print(line, file=sys.stderr)
    if arguments.check:
        for name in unspaced:
            print(name)
        return 1 if unspaced or failed else 0
    print(f"restyled {len(unspaced)} file(s)")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
