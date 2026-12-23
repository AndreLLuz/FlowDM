'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const read = file => fs.readFileSync(path.join(root, file), 'utf8');

const cargo = read('Cargo.toml');
assert.match(cargo, /^version = "0\.1\.5"$/m, 'Cargo version must be 0.1.5');
const manifest = JSON.parse(read('browser-extension/manifest.json'));
assert.equal(manifest.version, '0.1.5', 'extension version must be 0.1.5');
assert.match(read('build.rs'), /CARGO_PKG_VERSION/, 'Windows executable metadata must derive from Cargo');
assert.match(read('packaging/FlowDM-v015.iss'), /#define AppVersion "0\.1\.5"/, 'installer version must be 0.1.5');
const packageScript = read('scripts/package-v015.ps1');
assert.match(packageScript, /FlowDM-Setup-0\.1\.5-x64\.exe/);
assert.match(packageScript, /FlowDM-Portable-0\.1\.5-x64\.zip/);
assert.match(packageScript, /extensionManifest\.version -ne \$packageVersion/);
for (const locale of ['pt-BR', 'en-US']) {
  const manual = read(`help/${locale}/manual.txt`);
  assert.match(manual, /0\.1\.5/, `${locale} manual must identify version 0.1.5`);
  assert.match(manual, /Firefox.*Opera|Opera.*Firefox/, `${locale} manual must state unsupported browsers`);
  const html = read(`help/${locale}/index.html`);
  assert.match(html, /0\.1\.5/, `${locale} HTML help must identify version 0.1.5`);
  assert.match(html, /Firefox.*Opera|Opera.*Firefox/, `${locale} HTML help must state unsupported browsers`);
}
const release = read('docs/release-v0.1.5.md');
assert.match(release, /prévia experimental/);
assert.match(release, /Firefox e Opera ainda não têm suporte/);
assert.match(release, /Windows 10 e 11 \(x64\)/);
assert.match(read('README.md'), /Baixar FlowDM 0\.1\.5/);
assert.match(read('CHANGELOG.md'), /^## 0\.1\.5 — prévia experimental/m);
console.log('FlowDM 0.1.5 version, extension, help, installer, package and release text checks passed.');
