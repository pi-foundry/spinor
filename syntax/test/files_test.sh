#!/bin/sh
# Checks that need no editor: the generated files are up to date, the
# JSON and YAML parse, and nano's regular expressions are valid.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
syntax="$here/.."
python3 "$syntax/generate.py" --check
for f in "$syntax"/textmate/*.json "$syntax"/vscode/*.json "$syntax"/vscode/syntaxes/*.json; do
    python3 -c 'import json, sys; json.load(open(sys.argv[1]))' "$f"
done
python3 - "$syntax/sublime/Spine.sublime-syntax" <<'PY'
import re, sys
text = open(sys.argv[1]).read()
# Every match pattern compiles (Sublime's engine reads these as Oniguruma
# would; Python's re covers the features used here).
for line in text.splitlines():
    line = line.strip()
    if line.startswith("- match: '") or line.startswith("match: '"):
        pattern = line.split("'", 1)[1].rsplit("'", 1)[0].replace("''", "'")
        re.compile(pattern)
PY
sed -n 's/^color [a-z,]* "\(.*\)"$/\1/p' "$syntax/nano/spine.nanorc" | while IFS= read -r pattern; do
    echo | grep -E -- "$pattern" >/dev/null 2>&1 || [ $? -eq 1 ] || { echo "nano: bad regex $pattern"; exit 1; }
done
echo "files: ok"
