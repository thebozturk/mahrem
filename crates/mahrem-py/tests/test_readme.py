"""Paket sayfasındaki (README) Python örnekleri çalışır ve yazdıkları doğrudur.

Bloklar okuyucunun yapacağı gibi sırayla, aynı ad alanında çalışır.
- `print(...)` satırının hemen altındaki `# …` satırları beklenen çıktıdır.
- `ifade  # değer` satırında değer bir Python sabitiyse ifadenin sonucu ona
  eşit olmalıdır.
- NER modelini kullanan bloklar (`download_ner()`) yalnızca `MAHREM_NER_MODEL`
  (modelin dizini) verilince, indirme yerine o dizinle çalışır.
"""

import ast
import contextlib
import io
import os
import re
from pathlib import Path

README = Path(__file__).resolve().parents[1] / "README.md"
BLOCKS = re.findall(r"```python\n(.*?)```", README.read_text("utf-8"), re.S)


def _expected_output(block: str) -> list[str]:
    out: list[str] = []
    after_print = False
    for line in block.splitlines():
        stripped = line.strip()
        if after_print and stripped.startswith("# "):
            out.append(stripped[2:])
            continue
        after_print = stripped.startswith("print(")
    return out


def _inline_checks(block: str) -> list[tuple[str, object]]:
    checks = []
    for line in block.splitlines():
        code, sep, comment = line.partition("  # ")
        if not sep or code.startswith((" ", "#")):
            continue
        try:
            ast.parse(code, mode="eval")
            value = ast.literal_eval(comment.strip())
        except (SyntaxError, ValueError):
            continue
        checks.append((code, value))
    return checks


def test_readme_has_examples() -> None:
    assert len(BLOCKS) >= 3


def test_readme_examples_run_as_written() -> None:
    namespace: dict = {}
    model = os.environ.get("MAHREM_NER_MODEL")
    for block in BLOCKS:
        if "download_ner()" in block:
            if model is None:
                continue
            block = block.replace("mahrem.download_ner()", repr(model))
        stdout = io.StringIO()
        with contextlib.redirect_stdout(stdout):
            exec(compile(block, str(README), "exec"), namespace)
        assert stdout.getvalue().splitlines() == _expected_output(block), block
        for code, value in _inline_checks(block):
            assert eval(code, namespace) == value, code
