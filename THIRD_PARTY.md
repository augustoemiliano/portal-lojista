# Código e recursos de terceiros

Nenhum código de terceiros foi copiado para este repositório.

## Fontes

O protótipo e o portal (`web/`) carregam duas famílias pelo Google Fonts, sem cópia local:

- **Inter** — SIL Open Font License 1.1
- **Geist Mono** — SIL Open Font License 1.1

## Dependências do portal (`web/`)

Instaladas pelo npm, com versão fixada em `web/package.json` e no `web/package-lock.json`. Nenhum arquivo delas é copiado para o repositório.

| Pacote | Versão | Licença | Uso |
| --- | --- | --- | --- |
| solid-js | 1.9.20 | MIT | Biblioteca de interface |
| @solidjs/router | 1.0.3 | MIT | Rotas |
| vite | 8.4.0 | MIT | Servidor de desenvolvimento e build (dev) |
| vite-plugin-solid | 2.11.17 | MIT | Compila o JSX do Solid no Vite (dev) |
| typescript | 7.0.2 | Apache-2.0 | Typecheck (dev) |
| vitest | 5.1.2 | MIT | Testes (dev) |
| @solidjs/testing-library | 0.8.10 | MIT | Testes de componente (dev) |
| jsdom | 31.0.1 | MIT | DOM para os testes (dev) |

Linha 1.x do Solid: o Solid 2 estável exige `@solidjs/web` e o plugin do Vite para ele ainda está em pré-lançamento.

## Dependências do core (`core/`)

Baixadas pelo Cargo, com versão fixada no `core/Cargo.lock`. Nenhum arquivo delas é copiado para o repositório.

| Crate | Versão | Licença | Uso |
| --- | --- | --- | --- |
| time | 0.3.55 | MIT OR Apache-2.0 | Datas de calendário (vencimentos, vigência das tabelas) |
| proptest | 1.12.0 | MIT OR Apache-2.0 | Testes de propriedade (dev) |

## Dependências do core (`core/`)

Instaladas pelo Cargo, com versão fixada em `core/Cargo.lock`. Nenhum arquivo delas é copiado para o repositório.

| Crate | Versão | Licença | Uso |
| --- | --- | --- | --- |
| time | 0.3.55 | MIT OR Apache-2.0 | Datas (domain e API) |
| proptest | 1.12.0 | MIT OR Apache-2.0 | Testes de propriedade do domain (dev) |
| axum | 0.8.9 | MIT | Servidor HTTP da API |
| tokio | 1.54.1 | MIT | Runtime assíncrono |
| tower-http | 0.7.1 | MIT | Cabeçalhos de segurança e timeout |
| sqlx | 0.9.1 | MIT OR Apache-2.0 | PostgreSQL, migrations, SQL checado em compilação |
| serde / serde_json | 1.0.229 / 1.0.154 | MIT OR Apache-2.0 | JSON |
| argon2 | 0.6.0 | MIT OR Apache-2.0 | Hash de senha (Argon2id) e aleatoriedade do sistema para tokens |
| uuid | 1.29.3 | MIT OR Apache-2.0 | Validação do `Idempotency-Key` |

Imagem Docker de desenvolvimento: `postgres:17-alpine` (PostgreSQL License), só no `docker-compose.yml` local.

