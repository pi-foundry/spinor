#!/bin/sh
# Run every highlighter test whose tool is installed; skip the others.
#   sh syntax/test/run.sh
# Tools: python3 (+ pygments), ruby (+ rouge), node (+ highlight.js prismjs
# vscode-textmate vscode-oniguruma on NODE_PATH), vim, emacs.
set -u
here=$(cd "$(dirname "$0")" && pwd)
failed=0
run() {
    name=$1
    shift
    if "$@"; then :; else echo "FAILED: $name"; failed=1; fi
}
skip() { echo "skipped: $1 ($2)"; }

run files sh "$here/files_test.sh"
if python3 -c 'import pygments' 2>/dev/null; then run pygments python3 "$here/pygments_test.py"; else skip pygments "pip install pygments"; fi
if ruby -e 'require "rouge"' 2>/dev/null; then run rouge ruby "$here/rouge_test.rb"; else skip rouge "gem install rouge"; fi
if node -e 'require("highlight.js"); require("prismjs"); require("vscode-textmate"); require("vscode-oniguruma")' 2>/dev/null; then
    run javascript node "$here/js_test.js"
else
    skip "highlight.js, Prism, TextMate" "npm install highlight.js prismjs vscode-textmate vscode-oniguruma"
fi
if command -v vim >/dev/null; then run vim sh "$here/vim_test.sh"; else skip vim "not installed"; fi
if command -v emacs >/dev/null; then run emacs emacs --batch -l "$here/emacs_test.el"; else skip emacs "not installed"; fi
exit $failed
