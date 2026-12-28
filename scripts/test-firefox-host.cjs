const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const target = path.resolve(__dirname, '../target');
const directory = fs.mkdtempSync(path.join(target, 'item09-host-'));
const executable = path.join(directory, 'fluxodm-native-host.exe');
const manifest = path.join(directory, 'native-host-firefox.json');
const extensionId = 'flowdm@andrelluz.github.io';
try {
  fs.copyFileSync(path.join(target, 'release/fluxodm-native-host.exe'), executable);
  fs.writeFileSync(manifest, JSON.stringify({ name: 'br.com.fluxodm.bridge', path: executable, type: 'stdio', allowed_extensions: [extensionId] }));
  const message = Buffer.from(JSON.stringify({ version: 1, type: 'hello' }));
  const header = Buffer.alloc(4);
  header.writeUInt32LE(message.length);
  const input = Buffer.concat([header, message]);
  const call = args => spawnSync(executable, args, { input, windowsHide: true });
  const allowed = call([manifest, extensionId]);
  assert.equal(allowed.status, 0, allowed.stderr.toString());
  assert.equal(allowed.stdout.readUInt32LE(), allowed.stdout.length - 4);
  assert.equal(JSON.parse(allowed.stdout.subarray(4).toString()).ok, true);
  assert.notEqual(call([manifest, 'unknown@example.com']).status, 0);
  fs.writeFileSync(manifest, JSON.stringify({ allowed_extensions: [] }));
  assert.notEqual(call([manifest, extensionId]).status, 0);
  console.log('PASS: real Firefox host framing, fixed ID and manifest allowlist');
} finally {
  if (fs.existsSync(executable)) fs.unlinkSync(executable);
  if (fs.existsSync(manifest)) fs.unlinkSync(manifest);
  fs.rmdirSync(directory);
}
