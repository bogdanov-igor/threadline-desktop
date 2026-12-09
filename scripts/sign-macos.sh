#!/bin/sh
# Подпись отдельного исполняемого файла для macOS (dist/threadline-<версия>-darwin-*) сертификатом Developer ID
# с hardened runtime и правами для JIT встроенного Node. Окно приложения так не подписывается: Threadline.app
# и sidecar внутри подписывает сама сборка Tauri по APPLE_SIGNING_IDENTITY (README, «Подпись и заверение»).
#
#   THREADLINE_SIGN_IDENTITY="Developer ID Application: Имя (TEAMID)" scripts/sign-macos.sh [файл...]
#
# Без аргументов подписывает все dist/threadline-*-darwin-*. Удостоверение берётся из связки ключей.

set -eu

: "${THREADLINE_SIGN_IDENTITY:?укажите THREADLINE_SIGN_IDENTITY: имя сертификата Developer ID Application из связки ключей}"

ROOT=$(cd "$(dirname "$0")/.." && pwd)
ENTITLEMENTS="$ROOT/src-tauri/entitlements.plist"

if [ "$#" -eq 0 ]; then
  set -- "$ROOT"/dist/threadline-*-darwin-*
fi

for f in "$@"; do
  case "$f" in *.zip) continue ;; esac
  [ -f "$f" ] || { echo "нет файла $f" >&2; exit 1; }
  echo "• подпись $f"
  codesign --force --timestamp --options runtime \
    --entitlements "$ENTITLEMENTS" \
    --sign "$THREADLINE_SIGN_IDENTITY" "$f"
  codesign --verify --strict --verbose=2 "$f"
done
