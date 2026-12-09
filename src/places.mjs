// Папки приложения по правилам каждой системы: данные пользователя и кэш распакованных файлов.
// Те же пути считает оболочка окна (src-tauri/src/main.rs): меняются оба места вместе.

import { homedir } from 'node:os';
import { join } from 'node:path';

const nonEmpty = (v) => (typeof v === 'string' && v.trim() !== '' ? v.trim() : null);

/** Папка данных: настройка, база PGlite, хранилища. macOS — Application Support, Windows — %APPDATA%, Linux — XDG_DATA_HOME. */
export function dataDir(env = process.env, platform = process.platform, home = homedir()) {
  if (platform === 'darwin') return join(home, 'Library', 'Application Support', 'Threadline');
  if (platform === 'win32') return join(nonEmpty(env.APPDATA) ?? join(home, 'AppData', 'Roaming'), 'Threadline');
  return join(nonEmpty(env.XDG_DATA_HOME) ?? join(home, '.local', 'share'), 'threadline');
}

/** Кэш распакованных файлов среды: интерфейс, миграции, демо-проект, файлы PGlite. Удалить его можно в любой момент. */
export function cacheDir(env = process.env, platform = process.platform, home = homedir()) {
  if (platform === 'darwin') return join(home, 'Library', 'Caches', 'Threadline');
  if (platform === 'win32') return join(nonEmpty(env.LOCALAPPDATA) ?? join(home, 'AppData', 'Local'), 'Threadline', 'Cache');
  return join(nonEmpty(env.XDG_CACHE_HOME) ?? join(home, '.cache'), 'threadline');
}
