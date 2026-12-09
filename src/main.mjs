// Вход исполняемого файла: локальный режим Threadline (apps/server/src/local/run.ts) с папками этой системы.
// Один пользователь, вход выключен, адрес только 127.0.0.1. Маски и роли выключены сборкой: build.mjs подменяет
// packages/core/src/build-flags.ts, в исходниках сервера такого переключателя нет.
//
// Два способа запуска:
//   threadline-<версия>-<система>          из терминала: сервер, браузер, остановка Ctrl+C;
//   threadline-server --sidecar ...        из окна приложения: порт и папку передаёт оболочка, браузер не открывается,
//                                          а закрытый stdin (оболочка вышла или упала) останавливает сервер.

// Порядок импортов важен: защита выражений действует на выражения, созданные после неё, а пути сервера
// к файлам среды готовы только после распаковки.
import 'threadline/apps/server/src/regexp-guard.ts';
import { runtime } from './runtime.mjs';
import { logLine } from 'threadline/apps/server/src/logging.ts';
import { runLocal } from 'threadline/apps/server/src/local/run.ts';
import { DATA_DIR_ENV } from 'threadline/apps/server/src/local/names.ts';
import { dataDir } from './places.mjs';

/** Сколько ждать остановки сервера после закрытия stdin: дальше выход без неё. */
const STOP_LIMIT_MS = 10_000;

process.env.LOG_LEVEL ||= 'warn';

/** Необработанная ошибка: тип и код, без текста — он может повторять значения из логов. */
function fatal(e) {
  logLine('fatal', `Threadline остановлен ошибкой: ${String(e?.name ?? typeof e)}${e?.code ? ` ${String(e.code)}` : ''}`);
  process.exit(1);
}

process.on('uncaughtException', fatal);
process.on('unhandledRejection', fatal);
process.on('warning', (w) => {
  if (w.name !== 'ExperimentalWarning') logLine('warn', `предупреждение Node: ${w.name}${w.code ? ` ${w.code}` : ''}`);
});

function usage(defaultData) {
  return [
    'Threadline на своём компьютере: один пользователь, вход выключен, адрес только 127.0.0.1.',
    'Маски и роли в этой сборке выключены: номера карт и секреты видны как есть.',
    '',
    '  threadline [параметры]',
    '',
    'Параметры:',
    '  --port <номер>    порт; по умолчанию 8080 или следующий свободный',
    `  --data <папка>    папка данных; по умолчанию ${defaultData} или переменная ${DATA_DIR_ENV}`,
    '  --no-open         не открывать браузер',
    '  -h, --help        эта справка',
    '',
    'Остановить: Ctrl+C.',
  ].join('\n');
}

/** Свои параметры приложения убираются, остальное разбирает локальный режим. Без --data и переменной — папка системы. */
function localArgs(argv, env = process.env) {
  const sidecar = argv.includes('--sidecar');
  const args = argv.filter((a) => a !== '--sidecar');
  const hasData = args.some((a) => a === '--data' || a.startsWith('--data='));
  if (!hasData && !env[DATA_DIR_ENV]?.trim()) args.push('--data', dataDir(env));
  return { sidecar, args };
}

/** Оболочка окна закрыла stdin: сервер закрывается сам, с базой и блокировкой, и процесс выходит. */
function stopWithStdin(running) {
  let stopping = false;
  const stop = () => {
    if (stopping) return;
    stopping = true;
    setTimeout(() => process.exit(1), STOP_LIMIT_MS).unref();
    running.close().then(
      () => process.exit(0),
      () => process.exit(1),
    );
  };
  process.stdin.on('end', stop);
  process.stdin.on('close', stop);
  process.stdin.on('error', stop);
  process.stdin.resume();
}

async function main() {
  const argv = process.argv.slice(2);
  if (argv.includes('-h') || argv.includes('--help')) {
    console.log(usage(dataDir()));
    return 0;
  }
  const { sidecar, args } = localArgs(argv);
  if (runtime.extracted) console.log(`Файлы среды распакованы: ${runtime.dir}`);
  const result = await runLocal(args);
  if (typeof result === 'number') return result;
  if (sidecar) stopWithStdin(result);
  return null;
}

main().then((code) => {
  if (typeof code === 'number') process.exit(code);
}, fatal);
