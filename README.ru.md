<p align="center">
  <img src="docs/assets/banner.svg" alt="Threadline Desktop — Threadline на своём компьютере, в своём окне" width="100%">
</p>

<p align="center">
  <img src="docs/assets/badges/version.svg" alt="версия 0.3.1">
  <img src="docs/assets/badges/license.svg" alt="лицензия: PolyForm Noncommercial">
  <img src="docs/assets/badges/app.ru.svg" alt="приложение для macOS, следом Windows и Linux">
  <img src="docs/assets/badges/masks.ru.svg" alt="маски выключены">
  <img src="docs/assets/badges/node.ru.svg" alt="Node.js 24 внутри">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Русский</b>
</p>

---

Это [Threadline](https://github.com/bogdanov-igor/threadline) приложением.
Скачиваете один файл, открываете — и Threadline работает в своём окне: при
первом запуске демо-проект Demo Pay, свои Loki или Grafana подключаются на
одной странице, без Docker, без Node.js, без PostgreSQL и без входа.

Внутри тот же локальный режим, что запускает `pnpm local` в основном
репозитории, вместе с Node.js 24 в одном исполняемом файле, а вокруг него
небольшое окно на [Tauri](https://tauri.app) с системным WebView. Окно
запускает сервер на свободном порту `127.0.0.1`, показывает интерфейс, когда
сервер ответил, и останавливает сервер при выходе.

## Для кого оно и для кого нет

Мы сделали его для двух вещей: попробовать Threadline за пять минут и работать
со своими логами разработчиком на своей машине.

**В приложении выключены маски и роли.** Номера карт, секреты, телефоны и всё
остальное в логах видно как есть, а пользователь один и со всеми правами.
Это то, что нужно, когда отлаживаешь свой сервис. И ровно обратное тому, что
нужно поддержке и бизнесу: это не способ показать логи продакшена тем, кому их
видеть нельзя.

Для команды продукт — сервер: вход через ваш OIDC-провайдер, пять ролей, маски
на сервере до того, как что-то дойдёт до браузера, короткие ссылки. Он в
основном репозитории, см.
[Развёртывание для команды](https://github.com/bogdanov-igor/threadline/blob/main/README.ru.md#развёртывание-для-команды).
Компании, которой нужен Threadline, — к нам:
[Коммерческое использование](https://github.com/bogdanov-igor/threadline/blob/main/README.ru.md#коммерческое-использование).

Выключить маски может только эта сборка. У сервера для этого нет ни настройки,
ни переменной, ни параметра командной строки: см.
[Как выключены маски](#как-выключены-маски).

## Скачать и запустить

Готово для macOS 13.5 и новее на Apple silicon. Windows и Linux настроены и
будут собраны на этих системах следом; сервер внутри уже собирается для обеих.

1. Скачайте `Threadline_<версия>_aarch64.dmg` со страницы
   [Releases](https://github.com/bogdanov-igor/threadline-desktop/releases),
   откройте и перетащите Threadline в «Программы».
2. Откройте Threadline. Первый запуск распаковывает интерфейс и движок базы и
   создаёт папку данных с демо: несколько секунд, в окне «Запуск…». Следующие
   запуски — около секунды.
3. Ищите. Попробуйте `4111111234557893`, `07700 900001` или
   `0192f0a1-7b2c-7d3e-8f40-5a6b7c8d9e0f`, или нажмите пример под строкой
   поиска. Номер карты приходит целиком: маски выключены.

Приложение подписано сертификатом Developer ID и заверено Apple: скачанная копия
открывается сразу, без предупреждений.

`.dmg` весит около 55 МБ, приложение на диске около 142 МБ, почти всё это
Node.js и движок базы.

## Подключить свои Loki или Grafana

Откройте в меню интерфейса «Подключить хранилище» (`/admin/storages`): Loki
напрямую или через Grafana, с токеном или с логином и паролем. «Проверить»,
затем «Сохранить», без перезапуска. Дальше на страницах проектов создайте
проект и среду с метками своего приложения и форматом записей. Формат описан в
[config/README.md](https://github.com/bogdanov-igor/threadline/blob/main/config/README.md)
основного репозитория, раздел «Формат записей».

Threadline только читает: в Loki и Grafana уходят GET-запросы, токена с ролью
Viewer достаточно. Токены и пароли лежат в `storages.json` в папке данных, с
правами `0600`.

## Окно и меню

| Пункт меню | Что делает |
|---|---|
| О Threadline | версия и лицензия |
| Открыть в браузере | тот же интерфейс по адресу `http://127.0.0.1:<порт>/` в браузере по умолчанию; там его можно и установить приложением (PWA) |
| Папка данных | открывает папку данных в Finder, Проводнике или файловом менеджере |
| Выйти | останавливает сервер и закрывает приложение, `Cmd+Q` или `Ctrl+Q` |

Ссылки на другие сайты, например «Открыть в Grafana», открываются в браузере
по умолчанию, а не в окне. Скачанное, например CSV со сводной страницы, ложится
в «Загрузки». Меню говорит по-русски или по-английски, по языку системы; у
интерфейса свой переключатель.

Второй запуск не открывает второе окно, а выводит вперёд первое. Порт сервера
между запусками не меняется, поэтому интерфейс помнит тему и язык.

## Как остановить

Выйдите из приложения: Threadline → «Выйти», `Cmd+Q` или Dock → «Завершить».
В Windows и Linux выходом служит и закрытие окна. В macOS закрытое окно, как
обычно, оставляет приложение в Dock; щелчок по значку возвращает окно. Сервер
останавливается вместе с приложением: закрывает базу и освобождает папку
данных. Если окно упадёт, сервер заметит, что его вход закрыт, и остановится
сам.

## Где что лежит

| | Папка данных | Кэш |
|---|---|---|
| macOS | `~/Library/Application Support/Threadline` | `~/Library/Caches/Threadline` |
| Windows | `%APPDATA%\Threadline` | `%LOCALAPPDATA%\Threadline\Cache` |
| Linux | `${XDG_DATA_HOME:-~/.local/share}/threadline` | `${XDG_CACHE_HOME:-~/.cache}/threadline` |

В папке данных `threadline.yaml`, `storages.json`, база PGlite в `db/`,
справочник и логотипы, а также `threadline.log` — журнал сервера последнего
запуска. Другая папка: задайте `THREADLINE_DATA` перед запуском приложения.
Начать заново: выйдите и удалите папку.

В кэше то, что сервер читает с диска: интерфейс, миграции базы, демо-проект и
файлы PGlite. Каждая версия распаковывается в свою папку
`runtime/<версия>-<хэш>`, каждый файл сверяется с описью внутри исполняемого
файла; порченая папка заменяется целиком, а папка другой версии не
перезаписывается никогда. Папки старых версий можно удалить в любой момент.

## Без окна

Сервер — ещё и отдельная программа, по файлу на систему, для терминала:

```sh
./threadline-0.3.1-darwin-arm64                  # 8080 или следующий свободный порт, откроет браузер
./threadline-0.3.1-darwin-arm64 --port 8085 --no-open
./threadline-0.3.1-darwin-arm64 --data ~/threadline-work
```

По умолчанию у неё та же папка данных, что у приложения, остановка — `Ctrl+C`,
второй запуск с той же папкой открывает работающий. Файлы:
`threadline-<версия>-darwin-arm64`, `-darwin-x64`, `-win-x64.exe`, `-linux-x64`.

## Как выключены маски

В основном репозитории каждая функция маскирования доходит до сервера,
браузера и ядра через один модуль, `packages/core/src/search/mask-gate.ts`, а
он читает одну постоянную — `MASKS_ON` в `packages/core/src/build-flags.ts`.
Записана она буквально как `true`. Сервер и образ Docker работают прямо из
этих исходников, поэтому у них она всегда `true`, и модуль отдаёт сами функции
маскирования. Тест там следит, чтобы значение оставалось буквальным, модуль —
единственным, кто его читает, а все импорты маскирования шли через него.

Сборка этого репозитория подменяет `build-flags.ts` на `MASKS_ON = false`,
когда собирает сервер (esbuild) и интерфейс (Vite), и останавливается, если
подмена не случилась. Во время работы маски не включить и не выключить: задавать
нечего. Сервер отвечает `masksOff: true` в `/api/auth/me`, и интерфейс прячет
раздел «Маскирование» в настройках проекта; по его адресу — короткое объяснение.

## Сборка из исходников

Нужны Node.js 24, pnpm, Git, Rust из [rustup](https://rustup.rs) и командная
строка Tauri: `cargo install tauri-cli --version "^2" --locked`. На macOS —
инструменты командной строки Xcode, на Windows — сборочные инструменты Visual
Studio для C++ и WebView2, на Linux —
[зависимости Tauri](https://v2.tauri.app/start/prerequisites/) (WebKitGTK).

```sh
pnpm install
node scripts/fetch-threadline.mjs     # версия threadline из package.json — в ./threadline
node scripts/build.mjs                # сервер для всех четырёх систем: dist/ и src-tauri/binaries/
cargo tauri build                     # приложение для этой системы: src-tauri/target/release/bundle/
```

`build.mjs` собирает интерфейс и сервер из исходников threadline с
выключенными масками, складывает файлы, которые сервер читает во время работы,
в один архив, один раз скачивает официальные сборки Node.js 24 с nodejs.org в
`.cache/`, сверяет их с `SHASUMS256.txt` и вставляет сервер в каждую через
`postject` (single executable applications Node). `--targets darwin-arm64`
собирает одну систему; `--src <папка>` или `THREADLINE_SRC` берут исходники
threadline из любой папки, в том числе из рабочей копии.

Сервер собирается для любой системы на любой из них. Приложение кросс-сборки не
умеет: `cargo tauri build` на macOS даёт `.app` и `.dmg`, на Windows —
установщик, на Linux — `.deb` и AppImage. Цели Windows и Linux настроены в
`src-tauri/tauri.conf.json`, но ещё не собирались.

`node scripts/icon.mjs && cargo tauri icon build/icon-1024.png -o src-tauri/icons`
перерисовывает значки из знака threadline.

## Подпись и заверение (macOS)

По умолчанию ничего не подписано: сборка подписывает сервер без удостоверения,
чтобы он запускался на этом Mac. Для копий, которые откроют другие, один раз:

1. Создайте сертификат **Developer ID Application** (Xcode → Settings →
   Accounts → Manage Certificates или developer.apple.com) и держите его в
   связке ключей входа. Его имя покажет
   `security find-identity -v -p codesigning`.
2. Для заверения — пароль приложения для Apple ID (appleid.apple.com) или
   ключ API App Store Connect.
3. Для скриптов ниже сохраните данные в связке ключей:
   `xcrun notarytool store-credentials threadline-notary --apple-id <вы> --team-id <TEAMID>`.

**Приложение.** Tauri подписывает `Threadline.app` и сервер внутри с hardened
runtime и правами из `src-tauri/entitlements.plist` (JIT и неподписанная
исполняемая память, без них Node не работает), затем заверяет и прикрепляет
печать, если заданы переменные:

Так собираются выпуски: подпись при сборке, заверение и печать — профилем
notarytool из связки ключей, без пароля в переменных окружения.

```sh
export APPLE_SIGNING_IDENTITY="Developer ID Application: <Имя> (<TEAMID>)"
cargo tauri build
D=src-tauri/target/release/bundle/dmg/Threadline_<версия>_aarch64.dmg
xcrun notarytool submit "$D" --keychain-profile threadline-notary --wait
xcrun stapler staple "$D"
xcrun stapler staple src-tauri/target/release/bundle/macos/Threadline.app
```

Или всё силами Tauri, если заданы переменные:

```sh
export APPLE_SIGNING_IDENTITY="Developer ID Application: <Имя> (<TEAMID>)"
export APPLE_ID=<вы> APPLE_PASSWORD=<пароль приложения> APPLE_TEAM_ID=<TEAMID>
# или: APPLE_API_ISSUER, APPLE_API_KEY, APPLE_API_KEY_PATH
cargo tauri build
spctl -a -vvv src-tauri/target/release/bundle/macos/Threadline.app
```

**Программа без окна.**

```sh
THREADLINE_SIGN_IDENTITY="Developer ID Application: <Имя> (<TEAMID>)" scripts/sign-macos.sh
THREADLINE_NOTARY_PROFILE=threadline-notary scripts/notarize-macos.sh
```

К голому исполняемому файлу печать не прикрепить: macOS проверит заверение по
сети при первом запуске. Подпись для Windows (signtool) появится вместе со
сборкой под Windows: подпись Node внутри после вставки сервера уже
недействительна.

## Раскладка репозитория

```text
src/            вход сервера: папки данных, распаковка кэша, локальный режим
scripts/        build.mjs, fetch-threadline.mjs, icon.mjs, подпись и заверение для macOS
src-tauri/      окно: Rust, Tauri 2, меню, одна копия, сервер как sidecar
ui/             экраны окна «Запуск…» и ошибки
docs/assets/    картинки этой страницы
```

## Лицензия

[PolyForm Noncommercial 1.0.0](LICENSE) © 2026
**[Игорь Богданов](https://github.com/bogdanov-igor)** ·
**[Александр Иванов](https://github.com/freihor)**, та же лицензия, что у
[Threadline](https://github.com/bogdanov-igor/threadline/blob/main/README.ru.md#лицензия).
Личное использование, учёба и исследования бесплатны, компании нужна
коммерческая лицензия. Передавайте вместе с текстом лицензии и строкой
`Required Notice:` из начала [LICENSE](LICENSE). Это пересказ; решает текст
лицензии.
