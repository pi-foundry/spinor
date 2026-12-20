"""Lex every example with the Pygments lexer; fail on any Error token.

Run: python3 syntax/test/pygments_test.py   (needs: pip install pygments)
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "pygments"))

from pygments.token import Error, Keyword, Name  # noqa: E402
from spine_pygments import SpineLexer  # noqa: E402

examples = sorted((HERE.parent.parent / "examples").rglob("*.spn"))
bad = []
for path in examples:
    errors = [v for t, v in SpineLexer().get_tokens(path.read_text()) if t is Error]
    if errors:
        bad.append(f"{path.name}: {errors[:5]}")
if bad:
    sys.exit("pygments: error tokens\n" + "\n".join(bad))

sample = "func main() { spin go(M_PI); print(nil); return; }"
tokens = [(t, v) for t, v in SpineLexer().get_tokens(sample) if v.strip()]
for want in [(Keyword.Declaration, "func"), (Name.Function, "main"), (Keyword, "spin"),
             (Name.Constant, "M_PI"), (Name.Builtin, "print"), (Keyword.Constant, "nil")]:
    assert want in tokens, f"pygments: missing {want} in {tokens}"
print(f"pygments: {len(examples)} examples ok")
