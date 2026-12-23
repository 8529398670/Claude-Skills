#!/usr/bin/env python3
"""Build and test a webserver skill's template with parts cut out.

Every combination of 17 parts cannot be tested, so this runs the ones that find
broken dependencies: everything, nothing, each part alone, and each part removed.

    python3 check_features.py go-webserver|python-webserver|rust-webserver [--only webhooks,logs] [--set all,none] [--jobs 3]
        [--no-tests] [--frontend-only] [--python PATH]

--only runs a part's "alone" and "removed" sets. --no-tests stops after compiling,
which is quick. --frontend-only stops after the checks on static/, quicker still.
Python needs an interpreter with the app's requirements and httpx2, given by
--python; the default is the skill's demo virtualenv.

A failing set leaves its project in place and prints where. It exits 1 if any fails.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import importlib.util
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SKILLS = Path(__file__).resolve().parent.parent.parent
# Per package. Go's own limit is 10 minutes, which server/routes passes when
# several sets run at once.
GO_TIMEOUT = "45m"
LANGUAGE_SECTION = re.compile(r"([a-z0-9_]+):")
LANGUAGE_KEY = re.compile(r"  ([a-z0-9_]+):")
LITERAL_KEY = re.compile(r'I18n\.get\(\s*"([^"]+)"\s*\)')
LITERAL_ID = re.compile(r'Dom\.get\(\s*"([^"]+)"\s*\)')
GLOBAL_OBJECT = re.compile(r"^const ([A-Z]\w*) = \{", re.MULTILINE)
# A member of the Api object in api.js (a method, or a field like csrfToken),
# and a use of one anywhere else.
API_MEMBER = re.compile(r"^  (?:async\s+)?([A-Za-z_]\w*)\s*[(:]", re.MULTILINE)
API_USE = re.compile(r"\bApi\.([A-Za-z_]\w*)")
SCRIPT_SOURCE = re.compile(r'src="/js/([^"]+)"')
# A script the server makes, named by its path in the server's own code
# (server/brand/handler.go, app/core/brand.py). src="/js/..." is a page loading
# one, as the error page does, which does not make it.
MADE_SCRIPT = re.compile(r'(?<!=)"/js/([^"]+)"')
COMMENT = re.compile(r"(?:^|[ \t])//(?:[ \t].*)?$", re.MULTILINE)


def load_scaffold(skill: str):
    folder = SKILLS / skill / "scripts"
    sys.path.insert(0, str(folder))
    spec = importlib.util.spec_from_file_location("scaffold", folder / "scaffold.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def plans(scaffold, only: set[str], names: set[str]) -> dict[str, set[str]]:
    """Set name -> what is cut."""
    parts = [*scaffold.FEATURES, *scaffold.PIECES]

    def needed(name: str) -> set[str]:
        found = {name}
        for need in scaffold.needs_of(name):
            found |= needed(need)
        return found

    sets: dict[str, set[str]] = {}
    if not only:
        sets["all"] = set()
        sets["none"] = set(parts)
    for name in parts:
        if not only or name in only:
            sets[f"only-{name}"] = set(parts) - needed(name)
            sets[f"without-{name}"] = scaffold.with_dependents({name})
    return {key: value for key, value in sets.items() if not names or key in names}


def run(command: list[str], cwd: Path, timeout: int = 3000) -> tuple[bool, str]:
    try:
        done = subprocess.run(command, cwd=cwd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return False, f"timed out: {' '.join(command)}"
    return done.returncode == 0, done.stdout + done.stderr


def tail(text: str) -> str:
    """What failed, as far as the output says: Go's failing tests by name, each
    with what it said, or else the last lines that look like an error."""
    every = text.splitlines()
    named = [at for at, line in enumerate(every) if line.lstrip().startswith("--- FAIL") or line.startswith("panic: test timed out")]
    if named:
        return "\n".join(line for at in named[:10] for line in every[at:at + 3])
    lines = [line for line in text.splitlines() if line.startswith(("FAIL", "--- FAIL", "ERROR:", "#", "vet:", "error", "test result: FAILED")) or ".go:" in line or "Error" in line]
    return "\n".join((lines or text.splitlines())[-12:])


def language_keys(path: Path) -> set[str]:
    """Every section.key in language.yaml, which is only ever two levels deep."""
    keys: set[str] = set()
    section = ""
    for line in path.read_text(encoding="utf-8").splitlines():
        top = LANGUAGE_SECTION.match(line)
        if top:
            section = top.group(1)
        key = LANGUAGE_KEY.match(line)
        if key:
            keys.add(f"{section}.{key.group(1)}")
    return keys


def made_scripts(project: Path) -> set[str]:
    """The scripts the server makes itself, like brand.js, so not in static/js."""
    sources = [path for path in (project / "server").rglob("*.go") if not path.name.endswith("_test.go")]
    sources += [path for path in (project / "src").rglob("*.rs") if path.name != "tests.rs"]
    sources += [path for path in (project / "app").rglob("*.py") if "tests" not in path.parts[len(project.parts):]]
    return {name for path in sources for name in MADE_SCRIPT.findall(path.read_text(encoding="utf-8"))}


def frontend_problems(project: Path) -> list[str]:
    """What the pruned pages would trip over: a key, an element, a script or a
    global that went with a feature while something still asks for it. A script's
    elements are looked for on each page that loads it. A key built at run time,
    like "logs.kind_" + kind, is not literal, so it is not looked at."""
    pages = {path.name: path.read_text(encoding="utf-8") for path in sorted((project / "static").glob("*.html"))}
    scripts = {path.name: COMMENT.sub("", path.read_text(encoding="utf-8")) for path in (project / "static" / "js").glob("*.js")}
    keys = language_keys(project / "config" / "language.yaml")
    problems: list[str] = []

    for script, text in sorted(scripts.items()):
        problems += [f"{script}: no language key {key}" for key in sorted(set(LITERAL_KEY.findall(text)) - keys)]
    served = set(scripts) | made_scripts(project)
    loaded: set[str] = set()
    for name, page in pages.items():
        wanted = set(re.findall(r'\bdata-i18n="([^"]+)"', page)) | set(re.findall(r'\bdata-empty="([^"]+)"', page))
        for value in re.findall(r'\bdata-i18n-attr="([^"]+)"', page):
            wanted |= {pair.split(":", 1)[1] for pair in value.split(",")}
        problems += [f"{name}: no language key {key}" for key in sorted(wanted - keys)]
        ids = set(re.findall(r'\bid="([^"]+)"', page))
        sources = set(SCRIPT_SOURCE.findall(page))
        loaded |= sources
        problems += [f"{name}: loads /js/{source}, which is gone" for source in sorted(sources - served)]
        for script in sorted(sources & set(scripts)):
            problems += [f"{script}: no element #{element} on {name}" for element in sorted(set(LITERAL_ID.findall(scripts[script])) - ids)]
    problems += [f"{script}: no page loads it" for script in sorted(set(scripts) - loaded)]

    template = SKILLS / "webserver-frontend" / "template" / "static" / "js"
    defined = {name for text in scripts.values() for name in GLOBAL_OBJECT.findall(text)}
    every = {name for path in template.glob("*.js") for name in GLOBAL_OBJECT.findall(path.read_text(encoding="utf-8"))}
    for name in sorted(every - defined):
        # A line that asks `typeof Name` first is written to work without it.
        reference = re.compile(rf"\b{name}\.")
        guard = re.compile(rf"\btypeof\s+{name}\b")
        problems += [
            f"{script}: {name} is gone"
            for script, text in sorted(scripts.items())
            if any(reference.search(line) and not guard.search(line) for line in text.splitlines())
        ]

    # A call into api.js whose helper went with a feature, such as one left
    # inside another feature's block by mistake.
    if "api.js" in scripts:
        members = set(API_MEMBER.findall(scripts["api.js"]))
        for script, text in sorted(scripts.items()):
            problems += [f"{script}: no Api.{member}" for member in sorted(set(API_USE.findall(text)) - members)]
    return problems


def check(skill: str, name: str, cut: set[str], arguments: argparse.Namespace, base: Path) -> tuple[str, bool, str]:
    project = base / name
    scaffold = SKILLS / skill / "scripts" / "scaffold.py"
    ok, output = run([sys.executable, "-B", str(scaffold), str(project), "Check", "--tests", "--prune", ",".join(sorted(cut)) or "none"], base)
    if not ok:
        return name, False, tail(output)
    for script in sorted((project / "static" / "js").glob("*.js")):
        ok, output = run(["node", "--check", str(script)], project)
        if not ok:
            return name, False, output[-400:]
    problems = frontend_problems(project)
    if problems:
        return name, False, "\n".join(problems[:20])
    if arguments.frontend_only:
        shutil.rmtree(project, ignore_errors=True)
        return name, True, ""
    # A project that lost parts rewrites its API reference (scripts/api_docs.sh)
    # before its tests, which fail while it is stale. One with every part must
    # find nothing to rewrite: the template's copies are current.
    if skill == "go-webserver":
        regenerate = ["go", "test", "./server/routes", "-run", "^TestAPIDocsAreCurrent$", "-count=1", "-update"]
        steps = [["go", "vet", "./..."]] + ([] if arguments.no_tests else [regenerate, ["go", "test", "-timeout", GO_TIMEOUT, "./..."]])
    elif skill == "rust-webserver":
        # One target folder for every set, so the dependencies build once.
        # Cargo lets one build at a time into it: --jobs does not speed this up.
        cargo = ["env", f"CARGO_TARGET_DIR={base / 'cargo-target'}", "cargo"]
        regenerate = [*cargo, "test", "--quiet", "--", "--ignored", "write_the_reference_files"]
        steps = [[*cargo, "check", "--quiet"]] + ([] if arguments.no_tests else [regenerate, [*cargo, "test", "--quiet"]])
    else:
        regenerate = [arguments.python, "-m", "app.apidocs"]
        steps = [[arguments.python, "-m", "compileall", "-q", "app"]] + ([] if arguments.no_tests else [regenerate, [arguments.python, "-m", "unittest", "discover", "app/tests"]])
    generated = [project / "config" / file for file in ("api.json", "mcp.json", "api.md", "mcp.md")]
    shipped = {path: path.read_bytes() for path in generated if path.is_file()}
    for step in steps:
        ok, output = run(step, project)
        if not ok:
            return name, False, tail(output)
        if step is regenerate and not cut:
            stale = [path.name for path in generated if path.is_file() and shipped.get(path) != path.read_bytes()]
            if stale:
                return name, False, f"the template's config/{', config/'.join(stale)} out of date: run {skill}/scripts/refresh_api_docs.py"
    shutil.rmtree(project, ignore_errors=True)
    return name, True, ""


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("skill", choices=["go-webserver", "python-webserver", "rust-webserver"])
    parser.add_argument("--only", default="")
    parser.add_argument("--set", default="", help="run only these sets, by name")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--no-tests", action="store_true")
    parser.add_argument("--frontend-only", action="store_true", help="stop after node --check and the checks on static/")
    parser.add_argument("--python", default=str(Path.home() / ".cache" / "python-webserver-demo" / ".venv" / "bin" / "python"))
    arguments = parser.parse_args()
    scaffold = load_scaffold(arguments.skill)
    only = {name for name in arguments.only.split(",") if name}
    names = {name for name in arguments.set.split(",") if name}
    sets = plans(scaffold, only, names)
    base = Path(tempfile.mkdtemp(prefix="check-features-"))
    failed = 0
    with concurrent.futures.ThreadPoolExecutor(arguments.jobs) as pool:
        work = [pool.submit(check, arguments.skill, name, cut, arguments, base) for name, cut in sets.items()]
        for future in concurrent.futures.as_completed(work):
            name, ok, detail = future.result()
            print(f"{'ok  ' if ok else 'FAIL'} {name}", flush=True)
            if not ok:
                failed += 1
                print(f"     {base / name}\n     " + detail.replace("\n", "\n     "), flush=True)
    print(f"{len(sets) - failed} of {len(sets)} sets passed")
    if failed == 0:
        shutil.rmtree(base, ignore_errors=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
