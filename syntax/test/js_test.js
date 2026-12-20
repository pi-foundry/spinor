// Check the highlight.js, Prism and TextMate (VS Code, GitHub) grammars on
// every example. Run with the packages installed somewhere on NODE_PATH:
//   npm install highlight.js prismjs vscode-textmate vscode-oniguruma
//   NODE_PATH=path/to/node_modules node syntax/test/js_test.js
'use strict';
const fs = require('fs');
const path = require('path');
const assert = require('assert');

const syntax = path.join(__dirname, '..');
const examplesDir = path.join(syntax, '..', 'examples');
const examples = fs
  .readdirSync(examplesDir, { recursive: true })
  .filter((f) => f.endsWith('.spn'))
  .sort();
const read = (f) => fs.readFileSync(path.join(examplesDir, f), 'utf8');
const sample = 'func main() {\n    chan int c = chan(0);\n    spin worker(c, M_PI);\n    print(len("a\\n"), nil);\n    return;\n}\n';

// highlight.js
const hljs = require('highlight.js/lib/core');
hljs.registerLanguage('spine', require(path.join(syntax, 'highlightjs', 'spine.js')));
for (const f of examples) {
  const out = hljs.highlight(read(f), { language: 'spine', ignoreIllegals: false });
  assert.ok(!out.illegal, `highlight.js: illegal text in ${f}`);
}
const h = hljs.highlight(sample, { language: 'spine' }).value;
for (const want of ['<span class="hljs-keyword">func</span>', '<span class="hljs-title">main</span>',
  '<span class="hljs-keyword">spin</span>', '<span class="hljs-built_in">print</span>',
  '<span class="hljs-literal">nil</span>', '<span class="hljs-char escape_">\\n</span>']) {
  assert.ok(h.includes(want) || h.includes(want.replace('hljs-title', 'hljs-title function_')), `highlight.js: missing ${want} in ${h}`);
}
console.log(`highlight.js: ${examples.length} examples ok`);

// Prism
const Prism = require('prismjs');
global.Prism = Prism;
require(path.join(syntax, 'prism', 'prism-spine.js'));
const kinds = (tokens) => tokens.filter((t) => typeof t !== 'string').map((t) => `${t.type}:${t.content}`);
const p = kinds(Prism.tokenize(sample, Prism.languages.spine));
for (const want of ['keyword:func', 'function:main', 'keyword:spin', 'builtin:print', 'constant:M_PI', 'nil:nil', 'builtin-type:int']) {
  assert.ok(p.includes(want), `Prism: missing ${want} in ${p}`);
}
for (const f of examples) Prism.tokenize(read(f), Prism.languages.spine);
console.log(`prism: ${examples.length} examples ok`);

// TextMate, through VS Code's own engine
const vsctm = require('vscode-textmate');
const oniguruma = require('vscode-oniguruma');
const wasm = fs.readFileSync(path.join(path.dirname(require.resolve('vscode-oniguruma')), 'onig.wasm')).buffer;
const onigLib = oniguruma.loadWASM(wasm).then(() => ({
  createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
  createOnigString: (s) => new oniguruma.OnigString(s),
}));
const registry = new vsctm.Registry({
  onigLib,
  loadGrammar: async () => vsctm.parseRawGrammar(
    fs.readFileSync(path.join(syntax, 'textmate', 'spine.tmLanguage.json'), 'utf8'), 'spine.tmLanguage.json'),
});

function scopes(grammar, text) {
  const found = [];
  let state = vsctm.INITIAL;
  for (const line of text.split('\n')) {
    const r = grammar.tokenizeLine(line, state);
    for (const t of r.tokens) found.push([line.slice(t.startIndex, t.endIndex), t.scopes[t.scopes.length - 1]]);
    state = r.ruleStack;
  }
  return found;
}

registry.loadGrammar('source.spine').then((grammar) => {
  const s = scopes(grammar, sample);
  const has = (text, scope) => s.some(([t, sc]) => t === text && sc === scope);
  assert.ok(has('func', 'storage.type.function.spine'), 'TextMate: func');
  assert.ok(has('main', 'entity.name.function.spine'), 'TextMate: main');
  assert.ok(has('spin', 'keyword.other.concurrency.spine'), 'TextMate: spin');
  assert.ok(has('print', 'support.function.builtin.spine'), 'TextMate: print');
  assert.ok(has('M_PI', 'constant.other.spine'), 'TextMate: M_PI');
  assert.ok(has('\\n', 'constant.character.escape.spine'), 'TextMate: escape');
  for (const f of examples) {
    const all = scopes(grammar, read(f));
    // Every keyword outside strings and comments is scoped as one.
    for (const [text, scope] of all) {
      if (['func', 'return', 'spin', 'while', 'struct'].includes(text.trim())) {
        assert.ok(!scope.startsWith('source'), `TextMate: unscoped ${text} in ${f}`);
      }
    }
  }
  console.log(`textmate: ${examples.length} examples ok`);
});
