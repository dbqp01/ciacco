import { readFileSync } from 'node:fs';

// PostToolUse check: the Tauri command list in lib.rs and the invoke wrappers in
// api.ts must agree. Renames compile on both sides and only fail at runtime.
// shortcut: compares command names only, not argument keys; upgrade if argument
// drift starts reaching runtime.

let input = '';
process.stdin.on('data', (d) => (input += d));
process.stdin.on('end', () => {
    try {
        const root = process.env.CLAUDE_PROJECT_DIR || process.cwd();
        const file = (JSON.parse(input).tool_input?.file_path ?? '').replaceAll('\\', '/');
        if (!/(src-tauri\/src\/(lib|models)\.rs|src\/lib\/(api|types)\.ts)$/.test(file)) process.exit(0);

        const rust = readFileSync(`${root}/src-tauri/src/lib.rs`, 'utf8');
        const marker = 'generate_handler![';
        const start = rust.indexOf(marker);
        const end = rust.indexOf(']', start);
        if (start < 0 || end < 0) process.exit(0);
        const handlers = new Set(
            (rust.slice(start + marker.length, end).match(/(?:[a-z_][a-z0-9_]*::)*[a-z_][a-z0-9_]*/g) ?? [])
                .map((name) => name.split('::').pop()),
        );

        const api = readFileSync(`${root}/src/lib/api.ts`, 'utf8');
        const invokes = new Set(Array.from(api.matchAll(/invoke(?:<[^>]*>)?\(\s*['"]([a-z0-9_]+)['"]/g), (m) => m[1]));

        const rustOnly = [...handlers].filter((n) => !invokes.has(n));
        const tsOnly = [...invokes].filter((n) => !handlers.has(n));
        if (!rustOnly.length && !tsOnly.length) process.exit(0);

        console.error('IPC desincronizado.');
        console.error('Rust sin wrapper en api.ts:', rustOnly.join(', ') || '-');
        console.error('api.ts sin comando en Rust:', tsOnly.join(', ') || '-');
        process.exit(2);
    } catch (err) {
        // Never block an edit because the check itself failed.
        console.error('ipc-parity: no se pudo verificar:', err.message);
        process.exit(0);
    }
});
