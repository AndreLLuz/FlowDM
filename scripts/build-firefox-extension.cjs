const fs = require('node:fs');
const path = require('node:path');
const source = path.resolve(__dirname, '../browser-extension');
const destination = path.resolve(process.argv[2] || path.join(__dirname, '../target/release/browser-extension-firefox'));
fs.mkdirSync(destination, { recursive: true });
fs.cpSync(source, destination, { recursive: true });
const manifest = JSON.parse(fs.readFileSync(path.join(source, 'manifest.json'), 'utf8'));
delete manifest.key;
delete manifest.minimum_chrome_version;
manifest.background = { scripts: ['capture.js', 'context-menu.js', 'panel-policy.js', 'background.js'] };
// Firefox can hold a confirmed attachment response before its download UI opens.
manifest.permissions.push('webRequestBlocking');
manifest.host_permissions = ['http://*/*', 'https://*/*'];
manifest.browser_specific_settings = { gecko: {
  id: 'flowdm@andrelluz.github.io',
  strict_min_version: '128.0',
  data_collection_permissions: { required: ['browsingActivity', 'websiteActivity', 'authenticationInfo'] }
} };
fs.writeFileSync(path.join(destination, 'manifest.json'), JSON.stringify(manifest, null, 2) + '\n');
