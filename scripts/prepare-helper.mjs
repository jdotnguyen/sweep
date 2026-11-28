// Builds sweep-helper next to the app binary (target/debug or target/release).
// Tauri bundles every binary of the Cargo package, so the installer ships it
// beside sweep.exe, where the app looks for it.
//
// Usage: node scripts/prepare-helper.mjs [--release]

import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const tauri = fileURLToPath(new URL('../src-tauri', import.meta.url));
const args = ['build', '--manifest-path', join(tauri, 'Cargo.toml'), '--bin', 'sweep-helper'];
if (process.argv.includes('--release')) args.push('--release');
execFileSync('cargo', args, { stdio: 'inherit' });
console.log('sweep-helper built');
