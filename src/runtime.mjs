// Файлы, которые сервер читает с диска во время работы: интерфейс, миграции базы, демо-проект с логотипами,
// pglite.wasm и pglite.data. В исполняемом файле они лежат одним сжатым архивом (ресурс runtime.bin) с описью
// (runtime.json). Первый запуск распаковывает архив в кэш, в папку с версией и хэшем архива; следующие берут готовую.
// Модуль выполняется до кода сервера (main.mjs импортирует его раньше): пути вида import.meta.dirname в собранном
// файле указывают на globalThis.__threadlineRoot, который ставится здесь. Поэтому всё синхронно.

import { createHash, randomBytes } from 'node:crypto';
import { closeSync, existsSync, fsyncSync, mkdirSync, openSync, readdirSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { getAsset, getRawAsset, isSea } from 'node:sea';
import { gunzipSync } from 'node:zlib';
import { cacheDir } from './places.mjs';

const MAGIC = 'TLRT1\n';
const MARK = '.threadline-runtime';
const DAY_MS = 24 * 60 * 60 * 1000;
/** Папка другой версии, которую не запускали столько дней, удаляется: она осталась от прошлых версий. */
const STALE_DAYS = 7;
const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');

/** Опись и архив из ресурсов исполняемого файла. null — запуск не из него, а собранного файла через node. */
function embedded() {
  if (!isSea()) return null;
  const manifest = JSON.parse(getAsset('runtime.json', 'utf8'));
  return { manifest, archive: () => Buffer.from(getRawAsset('runtime.bin')) };
}

/** Папка готова: метка с тем же хэшем архива и все файлы описи на месте с теми же размерами. */
function ready(dir, manifest) {
  try {
    if (readFileSync(join(dir, MARK), 'utf8').trim() !== manifest.sha256) return false;
    return manifest.files.every((f) => statSync(join(dir, ...f.path.split('/'))).size === f.size);
  } catch {
    return false;
  }
}

/** Путь из описи: только вниз от корня, без «..», абсолютных путей и пустых частей. */
function safeParts(path) {
  const parts = path.split('/');
  if (parts.some((p) => p === '' || p === '.' || p === '..' || p.includes('\\') || p.includes(':'))) throw new Error(`недопустимый путь в архиве: ${path}`);
  return parts;
}

function writeFileDurable(path, data) {
  const fd = openSync(path, 'w', 0o644);
  try {
    writeSync(fd, data);
    fsyncSync(fd);
  } finally {
    closeSync(fd);
  }
}

/** Распаковка во временную папку рядом: архив и каждый файл сверяются с описью до того, как папка станет готовой. */
function unpack(tmp, manifest, archive) {
  const gz = archive();
  if (sha256(gz) !== manifest.sha256) throw new Error('архив в исполняемом файле повреждён: хэш не совпадает с описью');
  const buf = gunzipSync(gz);
  if (buf.subarray(0, MAGIC.length).toString('latin1') !== MAGIC) throw new Error('архив в исполняемом файле другого формата');
  const headerLen = buf.readUInt32LE(MAGIC.length);
  const start = MAGIC.length + 4 + headerLen;
  const index = JSON.parse(buf.subarray(MAGIC.length + 4, start).toString('utf8'));
  if (index.length !== manifest.files.length) throw new Error('архив и опись расходятся');
  let at = start;
  for (const [i, f] of index.entries()) {
    const want = manifest.files[i];
    if (f.path !== want.path || f.size !== want.size || f.sha256 !== want.sha256) throw new Error(`архив и опись расходятся: ${f.path}`);
    const data = buf.subarray(at, at + f.size);
    at += f.size;
    if (data.length !== f.size || sha256(data) !== f.sha256) throw new Error(`файл в архиве повреждён: ${f.path}`);
    const out = join(tmp, ...safeParts(f.path));
    mkdirSync(dirname(out), { recursive: true });
    writeFileDurable(out, data);
  }
  writeFileDurable(join(tmp, MARK), `${manifest.sha256}\n`);
}

/**
 * Готовая папка этой версии в кэше. Своя папка у каждой пары «версия + хэш архива»: другая версия, старше или новее,
 * свою папку не делит и не перезаписывает. Порченая папка этой же версии заменяется целиком, через переименование.
 */
export function ensureRuntime(manifest, archive, root = join(cacheDir(), 'runtime')) {
  const dir = join(root, `${manifest.version}-${manifest.sha256.slice(0, 12)}`);
  if (ready(dir, manifest)) return { dir, extracted: false };
  mkdirSync(root, { recursive: true, mode: 0o700 });
  const tmp = join(root, `.tmp-${process.pid}-${randomBytes(4).toString('hex')}`);
  try {
    unpack(tmp, manifest, archive);
    if (existsSync(dir)) {
      // Пока распаковывали, папку мог подготовить второй запуск: тогда берём его.
      if (ready(dir, manifest)) return { dir, extracted: false };
      const trash = `${dir}.broken-${process.pid}`;
      renameSync(dir, trash);
      rmSync(trash, { recursive: true, force: true });
    }
    renameSync(tmp, dir);
  } catch (e) {
    if (ready(dir, manifest)) return { dir, extracted: false };
    throw e;
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
  if (!ready(dir, manifest)) throw new Error(`распакованные файлы не совпали с описью: ${dir}`);
  return { dir, extracted: true };
}

/**
 * Уборка кэша после запуска. Метка своей папки обновляется при каждом запуске, поэтому её время — последний запуск
 * этой версии. Папки других версий, которые не запускали STALE_DAYS дней, удаляются: после обновления старая версия
 * уходит через неделю, а сервер старой версии, запущенный рядом прямо сейчас, свою папку не теряет. Брошенные
 * .tmp-* и .broken-* старше суток тоже удаляются. Ошибки уборки запуск не останавливают.
 */
export function pruneRuntimes(root, keep, now = Date.now()) {
  const removed = [];
  try {
    utimesSync(join(keep, MARK), new Date(now), new Date(now));
  } catch {}
  let names;
  try {
    names = readdirSync(root);
  } catch {
    return removed;
  }
  for (const name of names) {
    const dir = join(root, name);
    if (dir === keep) continue;
    try {
      const leftover = name.startsWith('.tmp-') || name.includes('.broken-');
      const at = leftover ? statSync(dir).mtimeMs : statSync(join(dir, MARK)).mtimeMs;
      if (now - at < (leftover ? DAY_MS : STALE_DAYS * DAY_MS)) continue;
    } catch {
      // Папка без метки: распаковка не дошла до конца. Ждём сутки по времени самой папки, вдруг она идёт сейчас.
      try {
        if (now - statSync(dir).mtimeMs < DAY_MS) continue;
      } catch {
        continue;
      }
    }
    try {
      rmSync(dir, { recursive: true, force: true });
      removed.push(name);
    } catch {}
  }
  return removed;
}

function resolveRoot() {
  const sea = embedded();
  // Собранный файл, запущенный через node: файлы среды лежат рядом с ним, в папке runtime.
  if (!sea) return { dir: join(__dirname, 'runtime'), extracted: false };
  const root = join(cacheDir(), 'runtime');
  const found = ensureRuntime(sea.manifest, sea.archive, root);
  pruneRuntimes(root, found.dir);
  return found;
}

export const runtime = resolveRoot();
globalThis.__threadlineRoot = runtime.dir;
