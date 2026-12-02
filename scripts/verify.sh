#!/usr/bin/env bash
# Verifies the core (format, lint, tests) and the web portal (style rule, typecheck,
# tests and production build).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$root/core"

echo "==> Core: format"
cargo fmt --check

echo "==> Core: lint"
cargo clippy --all-targets -- -D warnings

echo "==> Core: tests"
cargo test

cd "$root/web"

if [ ! -d node_modules ]; then
  echo "==> Installing dependencies (npm ci)"
  npm ci
fi

echo "==> Style rule: literal colors only in src/styles/tokens.css"
if grep -rnE '#[0-9A-Fa-f]{3,8}\b|rgba?\(|hsla?\(' src --include='*.css' --include='*.ts' --include='*.tsx' \
  | grep -v '^src/styles/tokens.css:' | grep -vE 'href="#|#conteudo'; then
  echo "FAIL: color literal outside tokens.css" >&2
  exit 1
fi
echo "ok"

echo "==> Typecheck"
npm run --silent typecheck

echo "==> Tests"
npm run --silent test

echo "==> Build"
npm run --silent build

echo "==> Dev-only gallery and API mock are not in the production bundle"
if grep -rq "ComponentsPage\|Cada componente em cada estado" dist; then
  echo "FAIL: /componentes leaked into the production build" >&2
  exit 1
fi
if grep -rq "mock-api\|mock-portal\|__mock\|TrigoBom2026\|Portal2026" dist; then
  echo "FAIL: the dev API mock leaked into the production build" >&2
  exit 1
fi
echo "ok"

echo "verify: all checks passed"
