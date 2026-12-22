#!/usr/bin/env node
'use strict';

// Build and stage the binary before `npm pack`/`npm publish`.
const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
const manifest = path.join(root, '..', 'Cargo.toml');
const build = spawnSync('cargo', [
  'build', '--locked', '--release', '--manifest-path', manifest,
  '--bin', 'ciacco', '--message-format=json-render-diagnostics',
], {
  encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 32 * 1024 * 1024,
});
if (build.error) throw build.error;
if (build.status !== 0) {
  process.exit(build.status === null ? 1 : build.status);
}

// Cargo reports the executable even on a cache hit or with a custom target directory.
const artifact = build.stdout.trim().split(/\r?\n/).map(line => JSON.parse(line)).find(
  event => event.reason === 'compiler-artifact' && event.target.name === 'ciacco'
    && event.target.kind.includes('bin') && event.executable
);
if (!artifact || path.basename(artifact.executable).toLowerCase() !== 'ciacco.exe') {
  throw new Error('Expected a Windows ciacco.exe from this Cargo build');
}
const target = path.join(root, 'bin', 'ciacco.exe');
fs.copyFileSync(artifact.executable, target);
console.log(`npm: staged ${target}`);
