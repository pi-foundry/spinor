# Spine syntax highlighting

Editor support and highlighters for Spine (`.spn` files), all generated
from one token list, [`spine.tokens.json`](spine.tokens.json), by
[`generate.py`](generate.py). Nothing here is written by hand except
those two files, this README and the tests, so the targets never drift
apart.

| Folder | For | Install |
| --- | --- | --- |
| `textmate/` | The TextMate grammar used by VS Code, GitHub Linguist, Shiki, JetBrains IDEs (TextMate Bundles) and Zed | Point your tool at `spine.tmLanguage.json` |
| `vscode/` | VS Code (and VSCodium, Cursor) | `cp -r syntax/vscode ~/.vscode/extensions/spine-lang`, or `npx @vscode/vsce package` in the folder |
| `sublime/` | Sublime Text 4 | Copy the folder into `Packages/User/Spine/` |
| `vim/` | Vim and Neovim | `set rtp+=/path/to/spinor/syntax/vim`, or copy the three folders into `~/.vim/` |
| `emacs/` | Emacs 25.1 or newer | `(add-to-list 'load-path "/path/to/spinor/syntax/emacs")` then `(require 'spine-mode)` |
| `nano/` | GNU nano | `include "/path/to/spinor/syntax/nano/spine.nanorc"` in `~/.nanorc` |
| `highlightjs/` | highlight.js 10 and 11 (web pages, many static site tools) | `hljs.registerLanguage('spine', require('./spine.js'))`, or load it after highlight.js in a browser |
| `prism/` | Prism (Docusaurus and many blogs) | Load `prism-spine.js` after Prism; use `language-spine` |
| `pygments/` | Pygments (Sphinx, MkDocs, `pygmentize`) | `pip install ./syntax/pygments`, then `pygmentize -l spine file.spn` |
| `rouge/` | Rouge (Jekyll, GitLab) | `require_relative "syntax/rouge/spine"` after `require "rouge"` |
| `linguist/` | A ready `languages.yml` entry for GitHub | See below |

Every target highlights the same things: keywords, the built-in types,
`true`, `false` and `nil`, the language built-ins and the stdlib
functions when called, struct names (capitalized), constants (ALL-CAPS),
numbers, strings with their escapes, chars, both kinds of comments, and
`<-`.

## On GitHub

GitHub highlights code with [Linguist](https://github.com/github-linguist/linguist)
and its TextMate grammars. Linguist adds a language only once it is in
wide use on GitHub: its contribution guide asks for at least 2,000 files
with the extension indexed in the last year, spread across many unrelated
repositories, and it does not take very new or hobby languages. Spine is
far from that, so a pull request to Linguist would be turned down today.
When the time comes, `linguist/languages.yml` and
`textmate/spine.tmLanguage.json` are what it needs, plus real-world
sample programs.

What works now: the repository's `.gitattributes` tells Linguist to show
`.spn` files with Go's highlighting (`func`, `chan`, `nil`, `struct` and
`<-` come out right; `spin`, `yield` and C-style declarations do not), and
keeps them out of the language statistics.

Rouge is not what GitHub uses: it is the Ruby highlighter behind Jekyll
(and so GitHub Pages sites built with Jekyll) and GitLab.

## Change the tokens

Edit `spine.tokens.json`, then:

```sh
python3 syntax/generate.py            # rewrite every target
sh syntax/test/run.sh                 # test what your machine has
```

`cargo test` checks that the token list matches the lexer's keywords, the
language built-ins and the standard library's functions, so adding a
keyword or a stdlib function without updating the list fails the tests.
`python3 syntax/generate.py --check` fails if a generated file is stale.

The tests run every example through Pygments, Rouge, highlight.js, Prism,
the TextMate grammar (with VS Code's own engine, `vscode-textmate`), Vim
and Emacs, and check a few tokens in each. Sublime Text and nano have no
batch mode, so for them the tests only check that the files parse and the
regular expressions compile.
