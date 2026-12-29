const fs = require('node:fs');
const path = require('node:path');
const source = path.resolve(__dirname, '../browser-extension');
const destination = path.resolve(process.argv[2] || path.join(__dirname, '../target/release/browser-extension-firefox'));
fs.mkdirSync(destination, { recursive: true });
fs.cpSync(source, destination, { recursive: true });
const manifest = JSON.parse(fs.readFileSync(path.join(source, 'manifest.json'), 'utf8'));
delete manifest.key;
delete manifest.minimum_chrome_version;
const loader = fs.readFileSync(path.join(source, 'background.js'), 'utf8');
const loaderLines = loader.trim().split(/\r?\n/);
if (loaderLines[0] !== '"use strict";' || loaderLines[1] !== 'if(typeof importScripts==="function"){' || loaderLines.at(-1) !== '}') {
  throw new Error('Unexpected extension background loader');
}
const scripts = loaderLines.slice(2, -1).map(line => {
  const match = line.trim().match(/^importScripts\("([a-z0-9-]+\.js)"\);$/);
  if (!match || !fs.statSync(path.join(source, match[1])).isFile()) {
    throw new Error('Invalid extension background script: ' + line);
  }
  return match[1];
});
if (!scripts.length || scripts.includes('background.js') || new Set(scripts).size !== scripts.length) {
  throw new Error('Invalid extension background script order');
}
manifest.background = { scripts: [...scripts, 'background.js'] };
// Firefox can hold a confirmed attachment response before its download UI opens.
manifest.permissions.push('webRequestBlocking');
manifest.host_permissions = ['http://*/*', 'https://*/*'];
manifest.browser_specific_settings = { gecko: {
  id: 'flowdm@andrelluz.github.io',
  strict_min_version: '128.0',
  data_collection_permissions: { required: ['browsingActivity', 'websiteActivity', 'authenticationInfo'] }
} };
fs.writeFileSync(path.join(destination, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
