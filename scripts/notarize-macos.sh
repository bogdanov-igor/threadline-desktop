#!/bin/sh
# Заверение (notarization) подписанного отдельного исполняемого файла для macOS через notarytool.
# Файл без оболочки .app заверяется в zip, а печать к нему не прикрепить: Gatekeeper проверяет заверение
# по сети при первом запуске. Окно приложения заверяет сама сборка Tauri (README, «Подпись и заверение»).
#
#   THREADLINE_NOTARY_PROFILE=<профиль из notarytool store-credentials> scripts/notarize-macos.sh [файл...]
#
# Без аргументов заверяет все dist/threadline-*-darwin-*. Сначала scripts/sign-macos.sh.

set -eu

: "${THREADLINE_NOTARY_PROFILE:?укажите THREADLINE_NOTARY_PROFILE: имя профиля, сохранённого командой xcrun notarytool store-credentials}"

ROOT=$(cd "$(dirname "$0")/.." && pwd)

if [ "$#" -eq 0 ]; then
  set -- "$ROOT"/dist/threadline-*-darwin-*
fi

for f in "$@"; do
  case "$f" in *.zip) continue ;; esac
  [ -f "$f" ] || { echo "нет файла $f" >&2; exit 1; }
  codesign --verify --strict "$f" || { echo "$f не подписан: сначала scripts/sign-macos.sh" >&2; exit 1; }
  zip="$f.zip"
  rm -f "$zip"
  # ditto сохраняет подпись и права файла внутри архива.
  ditto -c -k --keepParent "$f" "$zip"
  echo "• заверение $zip"
  xcrun notarytool submit "$zip" --keychain-profile "$THREADLINE_NOTARY_PROFILE" --wait
done
