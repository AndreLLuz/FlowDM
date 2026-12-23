'use strict';
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const read = name => fs.readFileSync(path.join(root, name), 'utf8');
const assert = (condition, message) => { if (!condition) throw new Error(message); };

const uiHelp = read('src/ui_help.rs');
assert(uiHelp.includes('https://github.com/AndreLLuz/FlowDM'), 'program repository link is missing');
assert(!/github\.com\/AndreLLuz\/FluxoDM/i.test(uiHelp), 'active program link still points to old repository');
for (const suffix of ['', '/issues', '/releases']) {
  assert(uiHelp.includes(`https://github.com/AndreLLuz/FlowDM${suffix}`), `missing program link ${suffix || '(repository)'}`);
}
assert(read('src/ui.rs').includes('FlowDM — gerenciador de downloads') && read('src/ui.rs').includes('FlowDM — download manager'), 'localized main window title is missing');
assert(read('src/ui.rs').includes('0x20 | 0x40 | if info.root'), 'custom menu does not expand the shortcut tab');
assert(read('src/browser_ipc.rs').includes('Flow Download Manager v'), 'legacy browser title compatibility was removed');

const cargo = read('Cargo.toml');
assert(/^version = "0\.1\.4"$/m.test(cargo), 'Cargo package version is not 0.1.4');
assert(cargo.includes('description = "FlowDM, an experimental download manager for Windows"'), 'Cargo description is not localized to the official brand');
const build = read('build.rs');
for (const expected of ['CARGO_PKG_VERSION', 'FILEVERSION {fixed_version}', 'PRODUCTVERSION {fixed_version}', 'VALUE "FileVersion", "{version}\\0"', 'VALUE "ProductVersion", "{version}\\0"', 'VALUE "ProductName", "{product_name}\\0"', 'VALUE "OriginalFilename", "{original_filename}\\0"', 'encode_utf16()', '0xff, 0xfe', 'cargo:rustc-link-arg-bin=fluxodm=', 'cargo:rustc-link-arg-bin=fluxodm-native-host=']) {
  assert(build.includes(expected), `Windows version resource generation is missing ${expected}`);
}
const manifest = JSON.parse(read('browser-extension/manifest.json'));
assert(manifest.version === '0.1.4', 'browser extension version is not 0.1.4');

for (const locale of ['pt-BR', 'en-US']) {
  const manual = read(`help/${locale}/manual.txt`);
  assert(!manual.includes('Flow Download Manager'), `${locale} help contains the retired product name`);
  assert(manual.includes('0.1.4'), `${locale} help does not identify installed version 0.1.4`);
  const html = read(`help/${locale}/index.html`);
  assert(!html.includes('Flow Download Manager'), `${locale} HTML help contains the retired product name`);
  assert(html.includes('0.1.4'), `${locale} HTML help does not identify version 0.1.4`);
}

const installer = read('packaging/FlowDM-v014.iss');
assert(installer.includes('#define AppVersion "0.1.4"'), 'installer version is not 0.1.4');
assert(installer.includes('flowdm-v014'), 'installer output directory is not versioned 0.1.4');
const packageScript = read('scripts/package-v014.ps1');
for (const expected of ['flowdm-v014', 'build-help-v014.cjs', 'FlowDM-v014.iss', 'FlowDM-Portable-0.1.4-x64.zip', 'FlowDM-Setup-0.1.4-x64.exe', 'SHA256SUMS.txt', 'GetVersionInfo', 'FileVersion is missing', 'ProductVersion is missing', 'OriginalFilename']) {
  assert(packageScript.includes(expected), `0.1.4 package pipeline is missing ${expected}`);
}
assert(read('README.md').includes('[Relatar um problema](../../issues)'), 'README issue link should stay repository-relative before rename');

console.log('Item 11 metadata, branding, active links, help and package checks passed.');
