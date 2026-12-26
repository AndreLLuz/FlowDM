'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const read = file => fs.readFileSync(path.join(root, file), 'utf8');

const cargo = read('Cargo.toml');
assert.match(cargo, /^version = "0\.1\.8"$/m);
const lock = read('Cargo.lock');
assert.match(lock, /\[\[package\]\]\s+name = "fluxodm"\s+version = "0\.1\.8"/);
const manifest = JSON.parse(read('browser-extension/manifest.json'));
assert.equal(manifest.version, '0.1.8');
assert.match(read('build.rs'), /CARGO_PKG_VERSION/);

const installer = read('packaging/FlowDM-v018.iss');
assert.match(installer, /#define AppVersion "0\.1\.8"/);
assert.match(installer, /OutputDir=\.\.\\target\\flowdm-v018\\package/);
const packageScript = read('scripts/package-v018.ps1');
assert.match(packageScript, /FlowDM-Setup-0\.1\.8-x64\.exe/);
assert.match(packageScript, /FlowDM-Portable-0\.1\.8-x64\.zip/);
assert.match(packageScript, /FlowDM-v018\.iss/);
assert.match(packageScript, /build-help-v018\.cjs/);

for (const locale of ['pt-BR', 'en-US']) {
  const manual = read(`help/${locale}/manual.txt`);
  assert.match(manual, /0\.1\.8/);
  assert.match(manual, /Check for updates at startup|Procurar atualizações ao iniciar/);
  const html = read(`help/${locale}/index.html`);
  assert.match(html, /0\.1\.8/);
}

assert.match(read('docs/release-v0.1.8.md'), /Chrome Web Store/);
assert.match(read('docs/release-v0.1.8.md'), /ainda não foi publicada/);
assert.match(read('README.md'), /0\.1\.8 está preparada localmente, mas ainda não foi publicada/);
assert.match(read('CHANGELOG.md'), /^## 0\.1\.8 — prévia experimental preparada/m);
console.log('FlowDM 0.1.8 version, extension, help, installer, package and release metadata checks passed.');
