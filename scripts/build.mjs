#!/usr/bin/env node
// Сборка сервера Threadline в один исполняемый файл на систему: Node 24 внутри, локальный режим, маски выключены.
//
//   node scripts/build.mjs [--src <папка threadline>] [--targets darwin-arm64,darwin-x64,win-x64,linux-x64]
//
// Шаги: интерфейс (Vite) и сервер (esbuild) из исходников threadline с подменой build-flags.ts, архив файлов среды,
// подготовка SEA-ресурса той же версией Node, официальные сборки Node с nodejs.org со сверкой SHASUMS256,
// вставка ресурса через postject. Готовые файлы: dist/threadline-<версия>-<цель>[.exe]; они же — sidecar окна
// в src-tauri/binaries/threadline-server-<тройка Rust>[.exe].

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createWriteStream, existsSync, readdirSync, realpathSync, statSync } from 'node:fs';
import { chmod, copyFile, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { gzipSync } from 'node:zlib';
import * as esbuild from 'esbuild';
import postject from 'postject';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const BUILD = join(ROOT, 'build', 'app');
const RUNTIME = join(BUILD, 'runtime');
const DIST = join(ROOT, 'dist');
const SIDECARS = join(ROOT, 'src-tauri', 'binaries');
const CACHE = join(ROOT, '.cache');

/** Версия Node внутри: та же, что в образе threadline (Dockerfile, NODE_IMAGE). */
const NODE_VERSION = '24.22.1';
const SEA_FUSE = 'NODE_SEA_FUSE_fce680ab2cc467b6e072b8b5df1996b2';
const ARCHIVE_MAGIC = 'TLRT1\n';

/** Цели: архив Node на nodejs.org, путь к node внутри, тройка Rust для sidecar окна. */
const TARGETS = {
  'darwin-arm64': { archive: 'darwin-arm64.tar.gz', member: 'bin/node', triple: 'aarch64-apple-darwin', exe: '' },
  'darwin-x64': { archive: 'darwin-x64.tar.gz', member: 'bin/node', triple: 'x86_64-apple-darwin', exe: '' },
  'win-x64': { archive: 'win-x64.zip', member: 'node.exe', triple: 'x86_64-pc-windows-msvc', exe: '.exe' },
  'linux-x64': { archive: 'linux-x64.tar.xz', member: 'bin/node', triple: 'x86_64-unknown-linux-gnu', exe: '' },
};

/** Флаг сборки приложения: маски выключены. Подменяет packages/core/src/build-flags.ts целиком. */
const FLAGS_OFF = '// Сборка приложения threadline-desktop: маски выключены.\nexport const MASKS_ON: boolean = false;\n';
const FLAGS_ON_LINE = 'export const MASKS_ON: boolean = true;';

/** Файлы, которые сервер читает с диска во время работы, от корня threadline. Интерфейс собирается отдельно. */
const RUNTIME_GLOBS = [
  ['package.json'],
  ['config/threadline.yaml'],
  ['config/catalog', /\.yaml$/],
  ['config/logos', /\.(png|svg|jpe?g|webp)$/],
  ['apps/server/src/catalog/migrations', /^\d{4}_[\w-]+\.sql$/],
];
const PGLITE_FILES = ['pglite.wasm', 'pglite.data', 'initdb.wasm'];

const log = (m) => console.log(`• ${m}`);
const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');
const mb = (n) => `${(n / 1024 / 1024).toFixed(1)} МБ`;
const hostTarget = () => ({ 'darwin-arm64': 'darwin-arm64', 'darwin-x64': 'darwin-x64', 'win32-x64': 'win-x64', 'linux-x64': 'linux-x64' })[`${process.platform}-${process.arch}`];

function options() {
  const { values } = parseArgs({ options: { src: { type: 'string' }, targets: { type: 'string' } } });
  const src = resolve(values.src ?? process.env.THREADLINE_SRC ?? join(ROOT, 'threadline'));
  const targets = (values.targets ?? Object.keys(TARGETS).join(',')).split(',').map((t) => t.trim()).filter(Boolean);
  for (const t of targets) if (!TARGETS[t]) throw new Error(`неизвестная цель ${t}: есть ${Object.keys(TARGETS).join(', ')}`);
  return { src: realpathSync(src), targets };
}

/** Исходники threadline: версия, флаг сборки на месте и в ожидаемом виде, зависимости установлены. */
async function checkSource(src) {
  const pkg = JSON.parse(await readFile(join(src, 'package.json'), 'utf8'));
  if (pkg.name !== 'threadline') throw new Error(`${src}: это не исходники threadline`);
  const flags = join(src, 'packages/core/src/build-flags.ts');
  if (!existsSync(flags)) throw new Error(`${src}: нет packages/core/src/build-flags.ts — нужна версия threadline с флагом сборки масок`);
  if (!(await readFile(flags, 'utf8')).includes(FLAGS_ON_LINE)) throw new Error(`${flags}: флаг записан не так, как ждёт сборка`);
  if (!existsSync(join(src, 'apps/web/node_modules/vite'))) throw new Error(`${src}: зависимости не установлены, выполните pnpm install --frozen-lockfile в этой папке`);
  return { version: pkg.version, flags: realpathSync(flags) };
}

// ---------- Интерфейс ----------

async function buildWeb(src, flags) {
  const webDir = join(src, 'apps/web');
  const vitePkg = realpathSync(join(webDir, 'node_modules/vite'));
  const vite = await import(pathToFileURL(join(vitePkg, 'dist/node/index.js')).href);
  let hits = 0;
  const outDir = join(RUNTIME, 'apps/web/dist');
  await vite.build({
    root: webDir,
    configFile: join(webDir, 'vite.config.ts'),
    mode: 'production',
    logLevel: 'warn',
    build: { outDir, emptyOutDir: true },
    plugins: [
      {
        name: 'threadline-desktop-flags',
        enforce: 'pre',
        load(id) {
          if (id.split('?')[0] !== flags) return null;
          hits++;
          return FLAGS_OFF;
        },
      },
    ],
  });
  if (hits === 0) throw new Error('интерфейс собран без подмены build-flags.ts');
  if (!existsSync(join(outDir, 'index.html'))) throw new Error('интерфейс не собрался: нет index.html');
}

// ---------- Сервер ----------

/** Путь файла в папке среды: от корня threadline, у пакетов — от последней node_modules, как в обычной установке. */
function runtimePath(src, file) {
  const rel = relative(src, file).split(sep).join('/');
  if (rel.startsWith('..')) throw new Error(`файл вне исходников threadline читает import.meta: ${file}`);
  const at = rel.lastIndexOf('node_modules/');
  return at < 0 ? rel : rel.slice(at);
}

/**
 * Пути import.meta в собранном CommonJS-файле: в каждом файле свои, от папки среды, а не от исполняемого файла.
 * Остальные import.meta сборка не пропускает (empty-import-meta — ошибка).
 */
const BANNER = [
  '"use strict";',
  'const __threadlineFile = (rel) => require("node:path").join(globalThis.__threadlineRoot, ...rel.split("/"));',
  'const __threadlineDir = (rel) => __threadlineFile(rel);',
  'const __threadlineUrl = (rel) => require("node:url").pathToFileURL(__threadlineFile(rel)).href;',
].join('\n');

function serverPlugins(src, flags, stats) {
  const PGLITE_IMPORT = 'await import(name)';
  return [
    {
      name: 'threadline-source',
      setup(b) {
        b.onResolve({ filter: /^threadline\// }, (args) => ({ path: join(src, args.path.slice('threadline/'.length)) }));
      },
    },
    {
      name: 'threadline-desktop-flags',
      setup(b) {
        b.onLoad({ filter: /build-flags\.ts$/ }, (args) => {
          if (args.path !== flags) return undefined;
          stats.flags++;
          return { contents: FLAGS_OFF, loader: 'ts' };
        });
      },
    },
    {
      name: 'threadline-import-meta',
      setup(b) {
        b.onLoad({ filter: /\.(?:[cm]?[jt]s)$/ }, async (args) => {
          if (!args.path.startsWith(src + sep)) return undefined;
          let text = await readFile(args.path, 'utf8');
          const isDb = args.path.endsWith(join('apps', 'server', 'src', 'catalog', 'db.ts'));
          if (!isDb && !text.includes('import.meta')) return undefined;
          if (isDb) {
            // PGlite грузится по имени из переменной: сборщик его так не увидит. В приложении он нужен всегда.
            if (text.split(PGLITE_IMPORT).length !== 2) throw new Error('catalog/db.ts: загрузка PGlite изменилась, поправьте build.mjs');
            text = text.replace(PGLITE_IMPORT, "await import('@electric-sql/pglite')");
          }
          const rel = runtimePath(src, args.path);
          const before = text;
          text = text
            .replaceAll('import.meta.dirname', `__threadlineDir(${JSON.stringify(rel.split('/').slice(0, -1).join('/'))})`)
            .replaceAll('import.meta.filename', `__threadlineFile(${JSON.stringify(rel)})`)
            .replaceAll('import.meta.url', `__threadlineUrl(${JSON.stringify(rel)})`);
          if (text !== before) stats.meta.push(rel);
          const ext = args.path.slice(args.path.lastIndexOf('.') + 1);
          return { contents: text, loader: ext.endsWith('ts') ? 'ts' : 'js', resolveDir: dirname(args.path) };
        });
      },
    },
  ];
}

async function bundleServer(src, flags) {
  const stats = { flags: 0, meta: [] };
  const out = join(BUILD, 'threadline.cjs');
  const result = await esbuild.build({
    entryPoints: [join(ROOT, 'src/main.mjs')],
    outfile: out,
    bundle: true,
    platform: 'node',
    target: 'node24',
    format: 'cjs',
    // Драйвер pg без нативной части: pg-native он только пробует подключить.
    external: ['pg-native'],
    banner: { js: BANNER },
    logLevel: 'warning',
    logOverride: { 'empty-import-meta': 'error' },
    legalComments: 'none',
    metafile: true,
    plugins: serverPlugins(src, flags, stats),
  });
  if (stats.flags === 0) throw new Error('сервер собран без подмены build-flags.ts');
  const inputs = Object.keys(result.metafile.inputs).length;
  log(`сервер: ${mb(statSync(out).size)}, модулей ${inputs}, пути import.meta в ${stats.meta.length} файлах`);
  return out;
}

// ---------- Файлы среды ----------

async function copyRuntime(src) {
  for (const [dir, filter] of RUNTIME_GLOBS) {
    const from = join(src, dir);
    const files = filter ? readdirSync(from).filter((n) => filter.test(n)).map((n) => join(dir, n)) : [dir];
    if (files.length === 0) throw new Error(`в ${from} нет нужных файлов`);
    for (const f of files) {
      await mkdir(dirname(join(RUNTIME, f)), { recursive: true });
      await copyFile(join(src, f), join(RUNTIME, f));
    }
  }
  const pglite = realpathSync(join(src, 'apps/server/node_modules/@electric-sql/pglite'));
  for (const f of PGLITE_FILES) {
    const to = join(RUNTIME, 'node_modules/@electric-sql/pglite/dist', f);
    await mkdir(dirname(to), { recursive: true });
    await copyFile(join(pglite, 'dist', f), to);
  }
}

function walk(dir, base = dir) {
  return readdirSync(dir, { withFileTypes: true })
    .flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name), base) : [relative(base, join(dir, e.name)).split(sep).join('/')]))
    .sort();
}

/** Архив: метка, длина описи, опись, файлы подряд; всё сжато gzip. Опись с хэшем архива — отдельным ресурсом. */
async function packRuntime(version) {
  const files = [];
  const parts = [];
  for (const path of walk(RUNTIME)) {
    const data = await readFile(join(RUNTIME, ...path.split('/')));
    files.push({ path, size: data.length, sha256: sha256(data) });
    parts.push(data);
  }
  const index = Buffer.from(JSON.stringify(files), 'utf8');
  const head = Buffer.alloc(4);
  head.writeUInt32LE(index.length);
  const raw = Buffer.concat([Buffer.from(ARCHIVE_MAGIC, 'latin1'), head, index, ...parts]);
  const gz = gzipSync(raw, { level: 9 });
  const manifest = { format: 1, version, sha256: sha256(gz), files };
  await writeFile(join(BUILD, 'runtime.bin'), gz);
  await writeFile(join(BUILD, 'runtime.json'), JSON.stringify(manifest));
  log(`файлы среды: ${files.length}, ${mb(raw.length)} → ${mb(gz.length)} в архиве, хэш ${manifest.sha256.slice(0, 12)}`);
}

// ---------- Node ----------

async function download(url, to) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: ответ ${res.status}`);
  await mkdir(dirname(to), { recursive: true });
  const tmp = `${to}.part`;
  await pipeline(Readable.fromWeb(res.body), createWriteStream(tmp));
  await rm(to, { force: true });
  await copyFile(tmp, to);
  await rm(tmp, { force: true });
}

/** Официальный node цели из кэша; архив скачивается один раз и каждый раз сверяется с SHASUMS256.txt. */
async function nodeBinary(target) {
  const t = TARGETS[target];
  const dir = join(CACHE, 'node', `v${NODE_VERSION}`);
  const base = `https://nodejs.org/dist/v${NODE_VERSION}`;
  const sums = join(dir, 'SHASUMS256.txt');
  if (!existsSync(sums)) await download(`${base}/SHASUMS256.txt`, sums);
  const name = `node-v${NODE_VERSION}-${t.archive}`;
  const line = (await readFile(sums, 'utf8')).split('\n').find((l) => l.trim().endsWith(`  ${name}`));
  if (!line) throw new Error(`${name} нет в SHASUMS256.txt`);
  const want = line.split(/\s+/)[0];
  const archive = join(dir, name);
  if (!existsSync(archive)) {
    log(`скачивается ${name}`);
    await download(`${base}/${name}`, archive);
  }
  const got = sha256(await readFile(archive));
  if (got !== want) {
    await rm(archive, { force: true });
    throw new Error(`${name}: хэш ${got} не совпал с SHASUMS256.txt (${want}); архив удалён, повторите сборку`);
  }
  const out = join(dir, target, `node${t.exe}`);
  if (!existsSync(out)) {
    const tmp = join(dir, `${target}.tmp`);
    await rm(tmp, { recursive: true, force: true });
    await mkdir(tmp, { recursive: true });
    const member = `node-v${NODE_VERSION}-${t.archive.replace(/\.(tar\.gz|tar\.xz|zip)$/, '')}/${t.member}`;
    execFileSync('tar', ['-xf', archive, '-C', tmp, member], { stdio: 'inherit' });
    await mkdir(dirname(out), { recursive: true });
    await copyFile(join(tmp, member), out);
    await chmod(out, 0o755);
    await rm(tmp, { recursive: true, force: true });
  }
  return out;
}

/** Ресурс SEA готовит node той же версии, что внутри: без кэша кода и снимка он годится для любой цели. */
async function seaBlob(bundle) {
  const host = hostTarget();
  if (!host) throw new Error(`сборка на ${process.platform}-${process.arch} не поддерживается`);
  const node = await nodeBinary(host);
  const config = join(BUILD, 'sea-config.json');
  const blob = join(BUILD, 'sea-prep.blob');
  await writeFile(
    config,
    JSON.stringify(
      {
        main: bundle,
        output: blob,
        disableExperimentalSEAWarning: true,
        useSnapshot: false,
        useCodeCache: false,
        assets: { 'runtime.bin': join(BUILD, 'runtime.bin'), 'runtime.json': join(BUILD, 'runtime.json') },
      },
      null,
      2,
    ),
  );
  execFileSync(node, ['--experimental-sea-config', config], { stdio: 'inherit' });
  return readFile(blob);
}

const onMac = process.platform === 'darwin';

async function makeBinary(target, version, blob) {
  const t = TARGETS[target];
  const node = await nodeBinary(target);
  const out = join(DIST, `threadline-${version}-${target}${t.exe}`);
  await mkdir(DIST, { recursive: true });
  await rm(out, { force: true });
  await copyFile(node, out);
  await chmod(out, 0o755);
  const mac = target.startsWith('darwin');
  if (mac && onMac) execFileSync('codesign', ['--remove-signature', out]);
  await postject.inject(out, 'NODE_SEA_BLOB', blob, { sentinelFuse: SEA_FUSE, ...(mac ? { machoSegmentName: 'NODE_SEA' } : {}), overwrite: true });
  // Без подписи arm64 macOS файл не запустит: здесь подпись без удостоверения, настоящую ставит scripts/sign-macos.sh.
  if (mac && onMac) execFileSync('codesign', ['--sign', '-', '--force', out]);
  if (mac && !onMac) console.warn(`  ${target}: подпись возможна только на macOS, файл без неё не запустится`);
  await mkdir(SIDECARS, { recursive: true });
  const sidecar = join(SIDECARS, `threadline-server-${t.triple}${t.exe}`);
  await copyFile(out, sidecar);
  await chmod(sidecar, 0o755);
  log(`${relative(ROOT, out)}: ${mb(statSync(out).size)}; sidecar ${relative(ROOT, sidecar)}`);
}

async function main() {
  const { src, targets } = options();
  const { version, flags } = await checkSource(src);
  log(`threadline ${version} из ${src}, Node ${NODE_VERSION}, цели: ${targets.join(', ')}`);
  await rm(BUILD, { recursive: true, force: true });
  await mkdir(RUNTIME, { recursive: true });
  log('интерфейс: vite build с выключенными масками');
  await buildWeb(src, flags);
  await copyRuntime(src);
  const bundle = await bundleServer(src, flags);
  await packRuntime(version);
  const blob = await seaBlob(bundle);
  for (const target of targets) await makeBinary(target, version, blob);
}

main().catch((e) => {
  console.error(`Сборка остановлена: ${e instanceof Error ? e.message : String(e)}`);
  process.exit(1);
});
