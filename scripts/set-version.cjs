// Run from the repository root: node scripts/set-version.cjs 1.2.3
const fs = require('node:fs');

const version = process.argv[2];
if (process.argv.length !== 3 || !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version || '')) {
  console.error('Usage: node scripts/set-version.cjs <major.minor.patch>');
  process.exit(1);
}

const semver = '\\d+\\.\\d+\\.\\d+';
const changes = new Map();
function replace(file, pattern, replacement) {
  const contents = changes.has(file) ? changes.get(file) : fs.readFileSync(file, 'utf8');
  const matches = [...contents.matchAll(pattern)];
  if (matches.length !== 1) throw new Error(`Expected one version entry in ${file}, found ${matches.length}`);
  changes.set(file, contents.replace(pattern, replacement));
}
try {
  for (const file of ['crates/core/Cargo.toml', 'crates/cli/Cargo.toml', 'src-tauri/Cargo.toml', 'installer/Cargo.toml']) {
    replace(file, new RegExp(`^(version = ")${semver}("\\s*)$`, 'gm'), `$1${version}$2`);
  }
  for (const name of ['mindswall-core', 'mindswall-cli', 'mindswall-desktop', 'mindswall-setup']) {
    replace('Cargo.lock', new RegExp(`(name = "${name}"\\r?\\nversion = ")${semver}("\\r?$)`, 'gm'), `$1${version}$2`);
  }
  for (const file of ['src-tauri/tauri.conf.json', 'installer/tauri.conf.json', 'ui/package.json', 'installer/ui/package.json']) {
    replace(file, new RegExp(`^(  "version": ")${semver}(",\\s*)$`, 'gm'), `$1${version}$2`);
  }
  for (const file of ['ui/package-lock.json', 'installer/ui/package-lock.json']) {
    replace(file, new RegExp(`^(  "version": ")${semver}(",\\s*)$`, 'gm'), `$1${version}$2`);
    replace(file, new RegExp(`("": \\{\\r?\\n      "name": "[^"]+",\\r?\\n      "version": ")${semver}(")`, 'g'), `$1${version}$2`);
  }
  replace('ui/src/main.tsx', new RegExp(`(footer-version">VERSION )${semver}(<)`, 'g'), `$1${version}$2`);
  replace('README.md', new RegExp(`(Version )${semver}( is in development)`, 'g'), `$1${version}$2`);
  for (const [file, contents] of changes) fs.writeFileSync(file, contents);
  console.log(`Updated MindsWall to ${version}.`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
