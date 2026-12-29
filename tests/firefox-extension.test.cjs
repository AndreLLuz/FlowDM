const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const vm = require('node:vm');

test('Firefox package keeps shared scripts and uses its own stable manifest', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'flowdm-firefox-'));
  try {
    const destination = path.join(directory, 'extension');
    execFileSync(process.execPath, [path.resolve(__dirname, '../scripts/build-firefox-extension.cjs'), destination]);
    const manifest = JSON.parse(fs.readFileSync(path.join(destination, 'manifest.json'), 'utf8'));
    const original = JSON.parse(fs.readFileSync(path.resolve(__dirname, '../browser-extension/manifest.json'), 'utf8'));
    assert.equal(manifest.browser_specific_settings.gecko.id, 'flowdm@andrelluz.github.io');
    assert.equal(manifest.manifest_version, 3);
    assert.equal(manifest.key, undefined);
    assert.equal(manifest.background.service_worker, undefined);
    const imported = [];
    vm.runInNewContext(fs.readFileSync(path.resolve(__dirname, '../browser-extension/background.js'), 'utf8'), {
      importScripts: name => imported.push(name)
    });
    assert.deepEqual(imported, [
      'capture.js', 'context-menu.js', 'panel-policy.js',
      'background-host.js', 'background-handoff.js', 'background-history-menu.js',
      'background-downloads.js', 'background-firefox.js', 'background-download-events.js',
      'background-action.js', 'background-messages.js'
    ]);
    assert.deepEqual(manifest.background.scripts, [...imported, 'background.js']);
    assert.deepEqual(manifest.content_scripts, original.content_scripts);
    assert.ok(manifest.permissions.includes('nativeMessaging'));
    assert.ok(manifest.permissions.includes('webRequestBlocking'));
    assert.deepEqual(manifest.host_permissions, ['http://*/*', 'https://*/*']);
    assert.ok(!original.permissions.includes('webRequestBlocking'));
    for (const script of manifest.background.scripts) {
      assert.deepEqual(fs.readFileSync(path.join(destination, script)), fs.readFileSync(path.resolve(__dirname, '../browser-extension', script)));
    }
  } finally {
    fs.rmSync(directory, { recursive: true });
  }
});

test('installer exposes Firefox and Opera and keeps Chromium registration shared', () => {
  const installer = fs.readFileSync(path.resolve(__dirname, '../packaging/FlowDM-v022.iss'), 'utf8');
  assert.match(installer, /Name: "Firefox"/);
  assert.match(installer, /Name: "Opera"/);
  assert.match(installer, /WizardIsTaskSelected\('BraveChrome'\) or WizardIsTaskSelected\('Opera'\)/);
  assert.match(installer, /WizardIsTaskSelected\('Firefox'\).*--Firefox/);
  assert.match(installer, /native-host-firefox\.json/);
});
