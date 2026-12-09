#!/bin/sh
# Выпуск Threadline Desktop для macOS: сборка с подписью Developer ID, заверение (notarization) и печать для
# приложения и образа диска, архив обновления из заверенного приложения с подписью ключом обновлений, манифест
# latest.json и команда gh для релиза. Релиз скрипт не создаёт и ничего не публикует: команду gh запускаете вы.
#
#   APPLE_SIGNING_IDENTITY="Developer ID Application: Имя (TEAMID)" scripts/release-macos.sh notes.txt [notes.ru.txt]
#
# notes.txt и notes.ru.txt — «Что нового» для окна обновления в приложении: простой текст, несколько строк,
# по-английски и по-русски. Без русского текста русская система покажет английский.
#
# Переменные:
#   APPLE_SIGNING_IDENTITY              сертификат Developer ID Application из связки ключей, обязательно
#   THREADLINE_NOTARY_PROFILE           профиль xcrun notarytool store-credentials, по умолчанию threadline-notary
#   TAURI_SIGNING_PRIVATE_KEY_PATH      ключ обновлений, по умолчанию ~/.tauri/threadline-updater.key
#   TAURI_SIGNING_PRIVATE_KEY_PASSWORD  пароль ключа; без переменной — из связки ключей (служба threadline-updater),
#                                       а если там нет — пустой
#
# Перед запуском: версия в package.json и src-tauri/Cargo.toml, исходники threadline закреплённой версии
# (node scripts/fetch-threadline.mjs), Node.js 24. Сервер скрипт собирает сам. Готовые файлы — в dist/v<версия>/.

set -eu

REPO=bogdanov-igor/threadline-desktop
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

die() {
  echo "$*" >&2
  exit 1
}
step() { echo "• $*"; }

# ---------- Проверки до сборки ----------

[ "$#" -ge 1 ] || die "укажите файл «Что нового»: scripts/release-macos.sh notes.txt [notes.ru.txt]"
NOTES=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
[ -s "$NOTES" ] || die "нет файла или он пуст: $1"
NOTES_RU=
if [ "$#" -ge 2 ]; then
  NOTES_RU=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
  [ -s "$NOTES_RU" ] || die "нет файла или он пуст: $2"
fi

: "${APPLE_SIGNING_IDENTITY:?укажите APPLE_SIGNING_IDENTITY: имя сертификата Developer ID Application из связки ключей}"
PROFILE=${THREADLINE_NOTARY_PROFILE:-threadline-notary}
KEY=${TAURI_SIGNING_PRIVATE_KEY_PATH:-$HOME/.tauri/threadline-updater.key}
[ -f "$KEY" ] || die "нет ключа обновлений $KEY: без него установленные копии не примут обновление"

NODE_MAJOR=$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)
[ "$NODE_MAJOR" -ge 24 ] || die "нужен Node.js 24, сейчас $(node --version 2>/dev/null || echo 'его нет'): например, nvm use 24"

VERSION=$(node -p 'require("./package.json").version')
CARGO_VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' src-tauri/Cargo.toml | head -n 1)
[ "$VERSION" = "$CARGO_VERSION" ] || die "версии расходятся: package.json $VERSION, src-tauri/Cargo.toml $CARGO_VERSION"

REF=$(node -p 'require("./package.json").threadline.ref')
[ -d threadline/.git ] || die "нет исходников threadline: node scripts/fetch-threadline.mjs"
[ "$(git -C threadline rev-parse HEAD)" = "$(git -C threadline rev-parse "$REF^{commit}" 2>/dev/null || true)" ] ||
  die "threadline не на закреплённой версии $REF: node scripts/fetch-threadline.mjs"

case $(uname -m) in
  arm64) ARCH=aarch64 SERVER_TARGET=darwin-arm64 ;;
  x86_64) ARCH=x86_64 SERVER_TARGET=darwin-x64 ;;
  *) die "неизвестная архитектура $(uname -m)" ;;
esac

# Пароль ключа — из переменной или связки ключей, в файлах его нет. У ключа без пароля — пустая строка.
if [ -z "${TAURI_SIGNING_PRIVATE_KEY_PASSWORD+set}" ]; then
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$(security find-generic-password -s threadline-updater -w 2>/dev/null || true)
fi
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD
# Сборке ключ передаётся содержимым в TAURI_SIGNING_PRIVATE_KEY (путь там она читает не всегда),
# команде signer sign — путём в TAURI_SIGNING_PRIVATE_KEY_PATH.
export TAURI_SIGNING_PRIVATE_KEY_PATH="$KEY"
unset TAURI_SIGNING_PRIVATE_KEY
export APPLE_SIGNING_IDENTITY
# Tauri только подписывает: заверение ниже, через профиль notarytool, без паролей в переменных.
unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID APPLE_API_ISSUER APPLE_API_KEY APPLE_API_KEY_PATH

BUNDLE=${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}/release/bundle
APP=$BUNDLE/macos/Threadline.app
DMG=$BUNDLE/dmg/Threadline_${VERSION}_${ARCH}.dmg
OUT=dist/v$VERSION
TARBALL=Threadline_${VERSION}_${ARCH}.app.tar.gz

# ---------- Сборка ----------

step "Threadline Desktop $VERSION, threadline $REF, $ARCH"
step "сервер: node scripts/build.mjs --targets $SERVER_TARGET"
node scripts/build.mjs --targets "$SERVER_TARGET"

step "приложение и образ диска с подписью $APPLE_SIGNING_IDENTITY"
rm -rf "$APP" "$DMG"
TAURI_SIGNING_PRIVATE_KEY=$(cat "$KEY") cargo tauri build --bundles app,dmg
[ -d "$APP" ] || die "сборка не дала $APP"
[ -f "$DMG" ] || die "сборка не дала $DMG"
codesign --verify --deep --strict "$APP"

rm -rf "$OUT"
mkdir -p "$OUT"

# ---------- Заверение и печать ----------

step "заверение приложения (профиль $PROFILE)"
ditto -c -k --keepParent "$APP" "$OUT/Threadline.app.zip"
xcrun notarytool submit "$OUT/Threadline.app.zip" --keychain-profile "$PROFILE" --wait
rm -f "$OUT/Threadline.app.zip"
xcrun stapler staple "$APP"

step "заверение образа диска"
xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
xcrun stapler staple "$DMG"

xcrun stapler validate "$APP"
xcrun stapler validate "$DMG"
spctl --assess --type execute --verbose=2 "$APP"

# ---------- Обновление ----------

# Архив из заверенного приложения, с печатью внутри: так его ждёт tauri-plugin-updater (Threadline.app в корне).
# Без расширенных атрибутов и файлов ._ — подпись и печать лежат в обычных файлах пакета.
step "архив обновления $TARBALL"
COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata --uid 0 --gid 0 --uname root --gname wheel \
  -czf "$OUT/$TARBALL" -C "$(dirname "$APP")" Threadline.app
cargo tauri signer sign "$OUT/$TARBALL" >/dev/null
[ -s "$OUT/$TARBALL.sig" ] || die "подпись архива не получилась"

cp "$DMG" "$OUT/"

step "манифест latest.json"
export VERSION
NOTES=$NOTES NOTES_RU=$NOTES_RU PLATFORM="darwin-$ARCH" SIG="$(cat "$OUT/$TARBALL.sig")" \
  URL="https://github.com/$REPO/releases/download/v$VERSION/$TARBALL" node -e '
    const { readFileSync } = require("node:fs");
    const e = process.env;
    const manifest = { version: e.VERSION, notes: readFileSync(e.NOTES, "utf8").trim() };
    if (e.NOTES_RU) manifest.notes_ru = readFileSync(e.NOTES_RU, "utf8").trim();
    manifest.pub_date = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
    manifest.platforms = { [e.PLATFORM]: { signature: e.SIG, url: e.URL } };
    process.stdout.write(JSON.stringify(manifest, null, 2) + "\n");
  ' >"$OUT/latest.json"

echo
echo "Готово: $OUT"
ls -l "$OUT"
echo
echo "Релиз (после git push и при описании релиза в release-notes.md):"
echo
echo "  gh release create v$VERSION --repo $REPO --title \"Threadline Desktop $VERSION\" --latest \\"
echo "    --notes-file release-notes.md \\"
echo "    $OUT/Threadline_${VERSION}_${ARCH}.dmg \\"
echo "    $OUT/$TARBALL \\"
echo "    $OUT/$TARBALL.sig \\"
echo "    $OUT/latest.json"
echo
echo "Установленные копии найдут обновление по .../releases/latest/download/latest.json, когда релиз станет последним."
