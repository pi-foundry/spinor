#!/bin/sh
# Load the Vim files on every example and check a few highlight groups.
# Run: sh syntax/test/vim_test.sh   (needs vim)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
rtp="$here/../vim"
out=$(mktemp)
for f in "$here"/../../examples/*.spn "$here"/../../examples/*/*.spn; do
    vim -Nu NONE -i NONE -es \
        -c "set rtp^=$rtp" -c 'filetype plugin on' -c 'syntax on' \
        -c "edit $f" \
        -c 'if &filetype !=# "spine" | cquit 3 | endif' \
        -c 'if &commentstring !=# "// %s" | cquit 4 | endif' \
        -c 'qall!' || { echo "vim: failed on $f"; exit 1; }
done
printf 'func main() {\n    spin go(M_PI);\n    print(nil); // done\n    return;\n}\n' >"$out.spn"
vim -Nu NONE -i NONE -es \
    -c "set rtp^=$rtp" -c 'filetype plugin on' -c 'syntax on' -c "edit $out.spn" \
    -c 'let g = {}' \
    -c 'for [l, c, w] in [[1,1,"spineDeclaration"],[2,5,"spineConcurrency"],[2,13,"spineConstant"],[3,5,"spineBuiltin"],[3,11,"spineNil"],[3,18,"spineLineComment"]] | if synIDattr(synID(l, c, 1), "name") !=# w | cquit 5 | endif | endfor' \
    -c 'qall!' || { echo "vim: highlight groups are wrong"; exit 1; }
rm -f "$out" "$out.spn"
echo "vim: ok"
