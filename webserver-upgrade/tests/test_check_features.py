"""The checks on static/ in scripts/check_features.py, on a small project."""
from __future__ import annotations

import importlib.util
import tempfile
import unittest
from pathlib import Path

FILE = Path(__file__).resolve().parent.parent / "scripts" / "check_features.py"

spec = importlib.util.spec_from_file_location("check_features", FILE)
check_features = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_features)

FILES = {
    "static/index.html": '<p id="home" data-i18n="app.title"></p>\n<script src="/js/brand.js"></script>\n<script src="/js/dom.js"></script>\n<script src="/js/i18n.js"></script>\n<script src="/js/app.js"></script>\n',
    "static/docs.html": '<p id="docs-root" data-i18n="docs.loading"></p>\n<script src="/js/dom.js"></script>\n<script src="/js/i18n.js"></script>\n<script src="/js/docs.js"></script>\n',
    "static/js/dom.js": "const Dom = {\n};\n",
    "static/js/i18n.js": "const I18n = {\n};\n",
    "static/js/app.js": 'Dom.get( "home" );\n',
    "static/js/docs.js": 'Dom.get( "docs-root" );\nI18n.get( "docs.loading" );\n',
    "config/language.yaml": 'app:\n  title: "App"\ndocs:\n  loading: "Loading"\n',
    "server/brand/handler.go": 'files := map[ string ]file{ "/js/brand.js": made }\n',
}


class FrontendProblemsTest(unittest.TestCase):
    def problems(self, **changes: str | None) -> list[str]:
        """The problems of FILES with some replaced, or left out with None."""
        files = {**FILES, **changes}
        with tempfile.TemporaryDirectory() as folder:
            for name, text in files.items():
                if text is None:
                    continue
                path = Path(folder) / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, encoding="utf-8")
            return check_features.frontend_problems(Path(folder))

    def test_a_whole_project_has_none(self) -> None:
        self.assertEqual(self.problems(), [])

    def test_a_page_cut_with_its_script_is_fine(self) -> None:
        self.assertEqual(self.problems(**{"static/docs.html": None, "static/js/docs.js": None}), [])

    def test_an_element_is_looked_for_on_the_page_that_loads_the_script(self) -> None:
        # index.html has #home, but docs.js does not run there.
        self.assertEqual(self.problems(**{"static/js/docs.js": 'Dom.get( "home" );\n'}), ["docs.js: no element #home on docs.html"])

    def test_an_element_that_went(self) -> None:
        page = FILES["static/index.html"].replace('id="home"', "")
        self.assertEqual(self.problems(**{"static/index.html": page}), ["app.js: no element #home on index.html"])

    def test_a_script_that_went(self) -> None:
        self.assertEqual(self.problems(**{"static/js/app.js": None}), ["index.html: loads /js/app.js, which is gone"])

    def test_a_script_no_page_loads(self) -> None:
        self.assertEqual(self.problems(**{"static/docs.html": None}), ["docs.js: no page loads it"])

    def test_a_made_script_must_be_made_by_the_server(self) -> None:
        gone = ["index.html: loads /js/brand.js, which is gone"]
        self.assertEqual(self.problems(**{"server/brand/handler.go": None}), gone)
        # A page or a test that names it does not make it.
        loads = {"server/brand/handler.go": None, "server/errorpage/errorpage.go": '<script src="/js/brand.js"></script>\n'}
        self.assertEqual(self.problems(**loads), gone)
        tested = {"server/brand/handler.go": None, "server/brand/brand_test.go": 'files[ "/js/brand.js" ]\n', "app/tests/test_brand.py": 'files[ "/js/brand.js" ]\n'}
        self.assertEqual(self.problems(**tested), gone)
        python = {"server/brand/handler.go": None, "app/core/brand.py": '{ "/js/brand.js": made }\n'}
        self.assertEqual(self.problems(**python), [])

    def test_a_language_key_that_went_is_found_on_every_page(self) -> None:
        self.assertEqual(
            self.problems(**{"config/language.yaml": 'app:\n  title: "App"\n'}),
            ["docs.js: no language key docs.loading", "docs.html: no language key docs.loading"],
        )


class TailTest(unittest.TestCase):
    def test_a_failing_go_test_is_named_past_the_panics(self) -> None:
        output = "--- FAIL: TestWalk (0.83s)\n    walk_test.go:346: no such file\n" + "\t/x/middleware.go:310 +0x44\n" * 30 + "FAIL\tcheck/server/routes\t3s\n"
        self.assertIn("--- FAIL: TestWalk (0.83s)\n    walk_test.go:346: no such file", check_features.tail(output))

    def test_other_output_keeps_its_last_errors(self) -> None:
        self.assertEqual(check_features.tail("fine\nERROR: test_x\nfine\n"), "ERROR: test_x")


if __name__ == "__main__":
    unittest.main()
