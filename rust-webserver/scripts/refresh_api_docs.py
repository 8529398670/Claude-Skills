#!/usr/bin/env python3
"""Rewrite the template's config/api.json, config/mcp.json, config/api.md and config/mcp.md.

They are written from the code, but the template itself cannot build: it is full
of {{PLACEHOLDERS}} that only scaffold.py fills in. So this scaffolds a project
with every part into a temporary folder, runs its scripts/api_docs.sh (the Rust
test that writes the reference files), and copies the four files back with the
project's name put back as {{PROJECT_NAME}}.

Run it after changing a route's declaration (#[route(...)] on its handler), an MCP
tool, or src/apidoc. webserver-upgrade/scripts/check_features.py fails while the
template's copies are out of date. The go-webserver and python-webserver skills
have the same script, and the three templates' files are identical.

    python3 refresh_api_docs.py

The temporary project compiles in a build directory kept between runs
(~/.cache/rust-webserver-refresh), so only the first run compiles every
dependency; the project's own path changes each time, so its crates still do.
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SKILL_DIR = Path(__file__).resolve().parent.parent
TEMPLATE = SKILL_DIR / "assets" / "template"
NAME = "Refresh"
FILES = ("api.json", "mcp.json", "api.md", "mcp.md")


def main() -> None:
    cache = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / "rust-webserver-refresh"
    cache.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        project = Path(folder) / "refresh"
        subprocess.run([sys.executable, "-B", str(SKILL_DIR / "scripts" / "scaffold.py"), str(project), NAME, "--prune", "none"], check=True, stdout=subprocess.DEVNULL)
        # CARGO_TARGET_DIR is for cargo itself; the server reads no environment.
        subprocess.run(["bash", "scripts/api_docs.sh"], cwd=project, check=True, env={**os.environ, "CARGO_TARGET_DIR": str(cache)})
        for name in FILES:
            text = (project / "config" / name).read_text(encoding="utf-8")
            text = text.replace(f'"title": "{NAME} API"', '"title": "{{PROJECT_NAME}} API"').replace(f"# {NAME} API\n", "# {{PROJECT_NAME}} API\n", 1).replace(f"# {NAME} MCP tools\n", "# {{PROJECT_NAME}} MCP tools\n", 1)
            (TEMPLATE / "config" / name).write_text(text, encoding="utf-8", newline="\n")
            print(f"wrote {TEMPLATE / 'config' / name}")


if __name__ == "__main__":
    if shutil.which("cargo") is None:
        sys.exit("needs cargo (https://rustup.rs/)")
    main()
