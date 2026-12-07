import { readFileSync } from 'node:fs';

const root = process.env.CLAUDE_PROJECT_DIR || process.cwd();
const pkg = JSON.parse(readFileSync(`${root}/package.json`, 'utf8')).version;
const cargo = readFileSync(`${root}/src-tauri/Cargo.toml`, 'utf8').match(/^version = "([^"]+)"/m)?.[1];
const conf = JSON.parse(readFileSync(`${root}/src-tauri/tauri.conf.json`, 'utf8')).version;

if (pkg !== cargo || cargo !== conf) {
    console.error(`Versiones distintas: package.json=${pkg} Cargo.toml=${cargo} tauri.conf.json=${conf}`);
    process.exit(1);
}
console.log(`Versión OK: ${pkg}`);
