"""The pruning step every webserver skill uses (scripts/prune.py in each)."""
from __future__ import annotations

import filecmp
import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path

SKILLS = Path(__file__).resolve().parent.parent.parent
FILE = SKILLS / "go-webserver" / "scripts" / "prune.py"

spec = importlib.util.spec_from_file_location("prune", FILE)
prune = importlib.util.module_from_spec(spec)
sys.modules["prune"] = prune
spec.loader.exec_module(prune)


class ExpressionTest(unittest.TestCase):
    def test_keeps(self) -> None:
        self.assertTrue(prune.keeps("a", set()))
        self.assertFalse(prune.keeps("a", {"a"}))
        self.assertTrue(prune.keeps("!a", {"a"}))
        self.assertFalse(prune.keeps("!a", set()))
        self.assertTrue(prune.keeps("a|b", {"a"}))
        self.assertFalse(prune.keeps("a|b", {"a", "b"}))


class TextTest(unittest.TestCase):
    def test_a_block_goes_with_its_markers(self) -> None:
        text = "one\n// >>> feature:a\ntwo\n// <<< feature:a\nthree\n"
        self.assertEqual(prune.prune_text(text, {"a"}), "one\nthree\n")
        self.assertEqual(prune.prune_text(text, set()), "one\ntwo\nthree\n")

    def test_every_comment_style(self) -> None:
        for opening, closing in (("//", ""), ("#", ""), ("/*", " */"), ("<!--", " -->")):
            text = f"{opening} >>> feature:a{closing}\ntwo\n{opening} <<< feature:a{closing}\nthree {opening} feature:a{closing}\nfour\n"
            self.assertEqual(prune.prune_text(text, {"a"}), "four\n", opening)
            self.assertEqual(prune.prune_text(text, set()), "two\nthree\nfour\n", opening)

    def test_blocks_nest(self) -> None:
        text = "# >>> feature:a\none\n# >>> feature:b\ntwo\n# <<< feature:b\n# <<< feature:a\n"
        self.assertEqual(prune.prune_text(text, {"b"}), "one\n")
        self.assertEqual(prune.prune_text(text, {"a"}), "")

    def test_the_opposite_of_a_feature(self) -> None:
        text = "// >>> feature:!a\nstub\n// <<< feature:!a\nreal // feature:a\n"
        self.assertEqual(prune.prune_text(text, {"a"}), "stub\n")
        self.assertEqual(prune.prune_text(text, set()), "real\n")

    def test_crlf_survives(self) -> None:
        text = "rem >>> feature:a\r\ntwo\r\nrem <<< feature:a\r\nthree\r\n"
        self.assertEqual(prune.prune_text(text, set()), "two\r\nthree\r\n")

    def test_a_string_that_mentions_a_feature_is_left_alone(self) -> None:
        text = 'key: "feature:a is not a marker here"\n'
        self.assertEqual(prune.prune_text(text, {"a"}), text)

    def test_broken_markers_stop_it(self) -> None:
        with self.assertRaises(prune.MarkerError):
            prune.prune_text("# >>> feature:a\n", set())
        with self.assertRaises(prune.MarkerError):
            prune.prune_text("# <<< feature:a\n", set())
        with self.assertRaises(prune.MarkerError):
            prune.prune_text("# >>> feature:a\n# <<< feature:b\n", set())


class SpecTest(unittest.TestCase):
    def test_paths_and_schemas(self) -> None:
        spec_text = json.dumps({
            "tags": [{"name": "A"}, {"name": "B"}],
            "paths": {
                "/a": {"x-feature": "a", "get": {"tags": ["A"], "responses": {"200": {"$ref": "#/components/schemas/A"}}}},
                "/b": {"get": {"tags": ["B"], "responses": {"200": {"$ref": "#/components/schemas/B"}}}},
            },
            "components": {"schemas": {"A": {"items": {"$ref": "#/components/schemas/Only"}}, "Only": {}, "B": {"type": "object"}}},
        })
        # Labels stay: the app's own generator writes them too.
        kept = json.loads(prune.prune_spec(spec_text, set()))
        self.assertEqual(kept["paths"]["/a"]["x-feature"], "a")
        self.assertEqual(sorted(kept["components"]["schemas"]), ["A", "B", "Only"])
        # A schema goes when nothing left refers to it, and so does one only it did.
        gone = json.loads(prune.prune_spec(spec_text, {"a"}))
        self.assertEqual(list(gone["paths"]), ["/b"])
        self.assertEqual(list(gone["components"]["schemas"]), ["B"])
        self.assertEqual(gone["tags"], [{"name": "B"}])
        self.assertTrue(prune.prune_spec(spec_text, set()).endswith("}\n"))

    def test_fields_go_with_their_feature(self) -> None:
        spec_text = json.dumps({"components": {"schemas": {
            "Me": {"type": "object", "required": ["id", "username"], "properties": {
                "id": {"type": "integer"},
                "username": {"type": "string", "x-feature": "a"},
                "themes": {"oneOf": [{"type": "array", "items": {"$ref": "#/components/schemas/Theme"}}, {"type": "null"}], "x-feature": "b"},
            }},
            "Empty": {"type": "object", "properties": {}},
            "Theme": {"type": "object"},
        }}, "paths": {"/me": {"get": {"responses": {"200": {"$ref": "#/components/schemas/Me"}, "201": {"$ref": "#/components/schemas/Empty"}}}}}})
        kept = json.loads(prune.prune_spec(spec_text, set()))
        self.assertEqual(sorted(kept["components"]["schemas"]["Me"]["properties"]), ["id", "themes", "username"])
        gone = json.loads(prune.prune_spec(spec_text, {"a", "b"}))
        schemas = gone["components"]["schemas"]
        self.assertEqual(list(schemas["Me"]["properties"]), ["id"])
        self.assertEqual(schemas["Me"]["required"], ["id"])
        # A schema only a removed field used goes; an empty one the generator wrote stays as it was.
        self.assertNotIn("Theme", schemas)
        self.assertEqual(schemas["Empty"]["properties"], {})


class TreeTest(unittest.TestCase):
    def test_a_tree(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "pkg").mkdir()
            (root / "pkg" / "only.go").write_text("// whole-file feature:a\npackage pkg\n")
            (root / "shared.go").write_text("keep\ncut // feature:a\n")
            (root / "off.go").write_text("// whole-file feature:!a\nstub\n")
            (root / "logo.png").write_bytes(b"\x89PNG feature:a")
            prune.prune_tree(root, {"a"})
            self.assertEqual(sorted(path.name for path in root.iterdir()), ["logo.png", "off.go", "shared.go"])
            self.assertEqual((root / "shared.go").read_text(), "keep\n")
            self.assertEqual((root / "off.go").read_text(), "stub\n")

    def test_mcp_json_goes_by_the_route_feature(self) -> None:
        """mcp.json names no features: a tool goes with its route's x-feature in
        api.json, which pruning takes out of that file afterwards."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "config").mkdir()
            spec = {"paths": {"/api/me": {"get": {}}, "/api/files": {"x-feature": "a", "get": {}, "post": {}}}}
            (root / "config" / "api.json").write_text(json.dumps(spec))
            manifest = {
                "http_only": [{"reason": "bytes", "route": "POST /api/files"}, {"reason": "x", "route": "GET /api/me"}],
                "tools": [{"name": "whoami", "route": "GET /api/me"}, {"name": "files_list", "route": "GET /api/files"}],
            }
            (root / "config" / "mcp.json").write_text(json.dumps(manifest))
            prune.prune_tree(root, {"a"})
            pruned = json.loads((root / "config" / "mcp.json").read_text())
            self.assertEqual([tool["name"] for tool in pruned["tools"]], ["whoami"])
            self.assertEqual([entry["route"] for entry in pruned["http_only"]], ["GET /api/me"])
            self.assertTrue((root / "config" / "mcp.json").read_text().endswith("}\n"))

    def test_the_markdown_is_rendered_from_what_is_left(self) -> None:
        """api.md and mcp.md are written again from the pruned api.json and
        mcp.json, by the renderer the generators use."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "config").mkdir()
            spec = {"info": {"title": "T API"}, "tags": [{"name": "A"}], "paths": {
                "/api/me": {"get": {"tags": ["A"], "summary": "Who", "responses": {}}},
                "/api/files": {"x-feature": "a", "get": {"tags": ["A"], "summary": "Files", "responses": {}}},
            }}
            (root / "config" / "api.json").write_text(json.dumps(spec))
            (root / "config" / "mcp.json").write_text(json.dumps({"tools": [{"name": "files_list", "route": "GET /api/files"}], "http_only": []}))
            (root / "config" / "api.md").write_text("stale\n")
            (root / "config" / "mcp.md").write_text("stale\n")
            prune.prune_tree(root, {"a"})
            api_md = (root / "config" / "api.md").read_text()
            self.assertIn("/api/me", api_md)
            self.assertNotIn("/api/files", api_md)
            mcp_md = (root / "config" / "mcp.md").read_text()
            self.assertTrue(mcp_md.startswith("# T MCP tools"))
            self.assertNotIn("files_list", mcp_md)

    def test_nothing_removed_still_clears_the_markers(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "only.go").write_text("// whole-file feature:a\npackage pkg\n")
            prune.prune_tree(root, set())
            self.assertEqual((root / "only.go").read_text(), "package pkg\n")


class TestsOffTest(unittest.TestCase):
    def test_strip_keeps_the_security_and_api_docs_files(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ("server/routes/api_docs_test.go", "server/routes/themes_test.go", "server/config/live.go",
                         "server/config/live_test.go", "server/config/testdata/a.yaml", "app/tests/test_a.py",
                         "app/tests/test_sessions.py", "app/tests/support.py"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text("x")
            prune.strip_tests(root)
            left = sorted(path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file())
            self.assertEqual(left, ["app/tests/support.py", "app/tests/test_sessions.py", "server/config/live.go", "server/routes/api_docs_test.go"])

    def test_config_default(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            config = Path(directory) / "config.yaml"
            self.assertFalse(prune.tests_by_default(config))
            config.write_text("# x\ntests: true  # on\n")
            self.assertTrue(prune.tests_by_default(config))


class RustTest(unittest.TestCase):
    def test_a_test_module_in_its_own_file_goes_with_its_declaration(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            files = {
                "src/main.rs": "mod db;\n\n#[cfg(test)]\nmod contract_tests;\n\nfn main() {}\n",
                "src/contract_tests.rs": "x\n",
                "src/db/mod.rs": "fn open() {}\n\n#[cfg( test )]\nmod tests;\n",
                "src/db/tests.rs": "x\n",
                "src/db/testdata/a.json": "{}\n",
                "src/time.rs": "fn now() {}\n\n#[cfg(test)]\nmod tests {\n}\n",
            }
            for name, text in files.items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text)
            prune.strip_tests(root)
            left = sorted(path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file())
            # contract_tests.rs is what scripts/api_docs.sh runs, so it stays.
            self.assertEqual(left, ["src/contract_tests.rs", "src/db/mod.rs", "src/main.rs", "src/time.rs"])
            self.assertEqual((root / "src/db/mod.rs").read_text(), "fn open() {}\n")
            self.assertEqual((root / "src/main.rs").read_text(), files["src/main.rs"])
            self.assertEqual((root / "src/time.rs").read_text(), files["src/time.rs"])

    def test_a_dependency_goes_with_its_feature(self) -> None:
        text = '[dependencies]\nreqwest = "0.13"  # feature:a\nurl = "2"\n'
        self.assertEqual(prune.prune_text(text, {"a"}), '[dependencies]\nurl = "2"\n')


class CopiesTest(unittest.TestCase):
    def test_every_skill_has_the_same_file(self) -> None:
        for skill in ("python-webserver", "rust-webserver"):
            with self.subTest(skill=skill):
                self.assertTrue(filecmp.cmp(FILE, SKILLS / skill / "scripts" / "prune.py", shallow=False))


if __name__ == "__main__":
    unittest.main()
