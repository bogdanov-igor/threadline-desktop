#!/usr/bin/env node
// Исходный значок приложения 1024×1024 из знака threadline (apps/web/scripts/icons.ts): та же подложка тёмной темы
// и та же нить, что у значков PWA, но с полями по сетке значков macOS. Дальше: cargo tauri icon build/icon-1024.png.
//   node scripts/icon.mjs [--src <папка threadline>]

import { mkdirSync, readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const { values } = parseArgs({ options: { src: { type: 'string' } } });
const src = realpathSync(resolve(values.src ?? process.env.THREADLINE_SRC ?? join(ROOT, 'threadline')));
const web = join(src, 'apps/web');
const icons = await import(pathToFileURL(join(web, 'scripts/icons.ts')).href);
const sharp = createRequire(join(web, 'package.json'))('sharp');

const SIZE = 1024;
// Сетка macOS: подложка 824 из 1024, скругление около 22%.
const TILE = 824;
const tokens = icons.themeTokens(readFileSync(icons.TOKENS_CSS, 'utf8'));
const tile = icons.tileSvg({ file: '', size: TILE, radius: 0.2237, scale: 0.64 }, tokens.dark);
const inner = tile.replace(/^<svg[^>]*>/, '').replace(/<\/svg>$/, '');
const off = (SIZE - TILE) / 2;
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}"><g transform="translate(${off} ${off})">${inner}</g></svg>`;
const out = join(ROOT, 'build', 'icon-1024.png');
mkdirSync(dirname(out), { recursive: true });
await sharp(Buffer.from(svg)).png({ compressionLevel: 9 }).toFile(out);
console.log(`значок: ${out}`);
