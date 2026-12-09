#!/usr/bin/env node
// Исходники threadline для сборки: версия из package.json (поле threadline.ref) в папку ./threadline и её зависимости.
//   node scripts/fetch-threadline.mjs [--ref <тег или коммит>] [--repo <адрес>]
// Для разработки клонировать не нужно: build.mjs берёт любую папку через --src или THREADLINE_SRC.

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const pin = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8')).threadline;
const { values } = parseArgs({ options: { ref: { type: 'string' }, repo: { type: 'string' } } });
const repo = values.repo ?? pin.repository;
const ref = values.ref ?? pin.ref;
const dir = join(ROOT, 'threadline');

const run = (cmd, args, cwd = ROOT) => execFileSync(cmd, args, { cwd, stdio: 'inherit', shell: process.platform === 'win32' });

if (!existsSync(join(dir, '.git'))) run('git', ['clone', '--filter=blob:none', '--no-checkout', repo, dir]);
run('git', ['fetch', '--tags', 'origin'], dir);
run('git', ['checkout', '--detach', ref], dir);
run('pnpm', ['install', '--frozen-lockfile'], dir);
console.log(`threadline ${ref} в ${dir}`);
