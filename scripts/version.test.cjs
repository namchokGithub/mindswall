const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const root = path.resolve(__dirname, '..');
const files = ['README.md', 'Cargo.lock', 'crates/core/Cargo.toml', 'crates/cli/Cargo.toml',
  'src-tauri/Cargo.toml', 'src-tauri/tauri.conf.json', 'ui/package.json', 'ui/package-lock.json',
  'ui/src/main.tsx', 'installer/Cargo.toml', 'installer/tauri.conf.json',
  'installer/ui/package.json', 'installer/ui/package-lock.json'];

function fixture(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'mindswall-version-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  for (const file of files) {
    fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
    fs.copyFileSync(path.join(root, file), path.join(dir, file));
  }
  return dir;
}
function run(dir, version) {
  return spawnSync(process.execPath, [path.join(root, 'scripts/set-version.cjs'), version], { cwd: dir, encoding: 'utf8' });
}

for (const newline of ['\n', '\r\n']) test(`updates all project versions with ${newline === '\n' ? 'LF' : 'CRLF'} lockfile lines`, t => {
  const dir = fixture(t);
  const lockPath = path.join(dir, 'Cargo.lock');
  fs.writeFileSync(lockPath, fs.readFileSync(lockPath, 'utf8').replace(/\r?\n/g, newline));
  const result = run(dir, '2.3.4');
  assert.equal(result.status, 0, result.stderr);
  for (const file of ['ui/package.json', 'installer/ui/package.json', 'src-tauri/tauri.conf.json', 'installer/tauri.conf.json']) {
    assert.equal(JSON.parse(fs.readFileSync(path.join(dir, file))).version, '2.3.4');
  }
  for (const file of ['ui/package-lock.json', 'installer/ui/package-lock.json']) {
    const lock = JSON.parse(fs.readFileSync(path.join(dir, file)));
    assert.equal(lock.version, '2.3.4');
    assert.equal(lock.packages[''].version, '2.3.4');
    const original = JSON.parse(fs.readFileSync(path.join(root, file)));
    assert.deepEqual(lock.packages['node_modules/@types/estree'], original.packages['node_modules/@types/estree']);
  }
  for (const file of ['crates/core/Cargo.toml', 'crates/cli/Cargo.toml', 'src-tauri/Cargo.toml', 'installer/Cargo.toml']) {
    assert.match(fs.readFileSync(path.join(dir, file), 'utf8'), /^version = "2\.3\.4"$/m);
  }
  const lock = fs.readFileSync(path.join(dir, 'Cargo.lock'), 'utf8');
  for (const name of ['mindswall-core', 'mindswall-cli', 'mindswall-desktop', 'mindswall-setup']) {
    assert.ok(lock.includes(`name = "${name}"${newline}version = "2.3.4"`));
  }
  assert.match(fs.readFileSync(path.join(dir, 'ui/src/main.tsx'), 'utf8'), /VERSION 2\.3\.4/);
  const readme = fs.readFileSync(path.join(dir, 'README.md'), 'utf8');
  assert.match(readme, /Version 2\.3\.4 is in development/);
  const originalReadme = fs.readFileSync(path.join(root, 'README.md'), 'utf8');
  assert.equal(readme.match(/version \S+ is available/)[0], originalReadme.match(/version \S+ is available/)[0]);
});

test('rejects invalid versions without changing any files', t => {
  const dir = fixture(t);
  const before = files.map(file => fs.readFileSync(path.join(dir, file), 'utf8'));
  assert.notEqual(run(dir, '1.02.3').status, 0);
  assert.deepEqual(files.map(file => fs.readFileSync(path.join(dir, file), 'utf8')), before);
});

test('does not change any files when a required version entry is missing', t => {
  const dir = fixture(t);
  const file = path.join(dir, 'ui/src/main.tsx');
  fs.writeFileSync(file, 'missing footer');
  const before = files.map(name => fs.readFileSync(path.join(dir, name), 'utf8'));
  assert.notEqual(run(dir, '2.3.4').status, 0);
  assert.deepEqual(files.map(name => fs.readFileSync(path.join(dir, name), 'utf8')), before);
});
