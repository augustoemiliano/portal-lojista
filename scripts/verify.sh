#!/usr/bin/env bash
# Verifies the core (format, lint, unit and integration tests) and the web portal (style
# rule, typecheck, tests and production build). Integration tests need Docker and sqlx-cli.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$root/core"

echo "==> Core: format"
cargo fmt --check

echo "==> Core: lint (SQL checked from the committed .sqlx metadata, no database)"
SQLX_OFFLINE=true cargo clippy --all-targets -- -D warnings

if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
  echo "==> Core: Postgres (docker compose)"
  docker compose -f "$root/docker-compose.yml" up -d --wait db
  export DATABASE_URL="postgres://portal:portal@127.0.0.1:54329/portal"

  echo "==> Core: migrations and .sqlx metadata match the queries (needs sqlx-cli)"
  cargo sqlx migrate run --source api/migrations
  cargo sqlx prepare --workspace --check -- --all-targets

  echo "==> Core: tests (unit + integration against Postgres)"
  cargo test -- --include-ignored
else
  echo "==> Core: tests (unit only)"
  echo "SKIP: Docker is not available, so the integration tests against Postgres did NOT run." >&2
  SQLX_OFFLINE=true cargo test
fi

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
