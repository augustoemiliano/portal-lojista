# Portal do Lojista

Portal para o lojista que vende no cartão acompanhar quanto vai receber e em que dia, entender a taxa de cada venda e simular a antecipação de parcelas com o custo à vista antes de confirmar.

Projeto pessoal, em fase de protótipo.

## O problema

Quem vende parcelado raramente sabe quando cada parcela cai, a taxa do extrato não bate com a combinada e antecipar recebíveis costuma ser uma caixa-preta. O portal existe para responder, sem perguntar a ninguém: quanto entra na conta e em que dia.

## Protótipo

**[Abrir o protótipo online](https://claude.ai/artifact/TqKQY7H6yyADqbhkMCVdkp)**

O protótipo é uma página única, sem build e sem dependências instaladas. Para rodar localmente, baixe o repositório e abra `prototype/index.html` no navegador.

Telas:

- Entrar e criar conta (em dois passos, com a tela de cadastro em análise)
- Início, com os recebimentos da semana, as vendas do dia e do mês e o que dá para antecipar
- Agenda de recebíveis, por dia e por parcela
- Simulador de antecipação, por parcela, por dia ou tudo até uma data
- Vendas, por dia, com período, filtro por forma de pagamento e busca por valor
- Detalhe da venda, com bruto, taxa (comparada com a tabela vigente), líquido e parcelas
- Extrato, lançamento a lançamento, com exportação em CSV
- Minhas taxas, com a calculadora "Quanto eu recebo?", a tabela vigente e a anterior
- Antecipações feitas e minha conta
- Recuperar senha, ajuda, páginas de erro, termos de uso e política de privacidade (textos de exemplo)

Backoffice (em "Áreas: backoffice", na faixa do topo):

- Entrar, lista de lojistas com filtro, busca e carregamento por blocos
- Página do lojista, com conferências do cadastro, aprovar, recusar e trocar a tabela de taxas
- Novo lojista, já com a tabela de taxas
- Tabelas de taxas: várias tabelas, cada uma com versão vigente, versões agendadas (editar e cancelar) e versões anteriores
- Auditoria

A faixa no topo troca o cenário (loja com vendas, loja sem vendas, erro ao entrar e falha ao antecipar) e dá atalho para as páginas de erro.

Todos os dados são fictícios. O custo da antecipação é uma conta fixa só para o protótipo, e nenhuma operação envolve dinheiro real.

## Próximos passos

1. Testar o protótipo com teclado e leitor de tela.
2. Desenvolver o portal em SolidJS, sobre um core em Rust que calcula parcelas e lançamentos. O portal só exibe o que o core projetou; ele não calcula valores.

## Desenvolvimento

O portal fica em `web/` (SolidJS, Vite e TypeScript estrito). Precisa de Node 22.12 ou mais novo.

```sh
cd web
npm ci            # instala as versões fixadas no package-lock.json
npm run dev       # abre em http://localhost:5173
```

Em desenvolvimento, `/componentes` mostra cada componente em cada estado, com troca de tema claro e escuro. A página não entra no build de produção.

Para verificar tudo antes de um commit, na raiz:

```sh
./scripts/verify.sh
```

O script roda `cargo fmt --check`, `cargo clippy` e `cargo test` no core e, no portal, confere que nenhuma cor literal aparece fora de `web/src/styles/tokens.css`, roda o typecheck, os testes (Vitest) e o build, e garante que `/componentes` ficou fora do bundle.

Já falam com a API do contrato (`docs/api/openapi.yaml`):

- as telas de acesso: entrar, criar conta, cadastro em análise, recuperar senha, sessão expirada, fora do ar e página não encontrada;
- as de recebíveis: início, agenda de recebíveis (um dia por linha, parcelas ao abrir o dia), vendas e detalhe da venda.

Antecipação, extrato, taxas, conta e ajuda ainda são rotas vazias, marcadas "em construção". O portal não calcula valores nem datas: só mostra o que o core devolver.

#### API em desenvolvimento

O core ainda não tem servidor HTTP. Por isso, `npm run dev` responde `/v1/*` com um mock que segue o contrato (`web/dev/mock-api.ts`): mesmos códigos, erros RFC 7807 com `errors[].field`, cookie de sessão `HttpOnly` e token CSRF. O mock só existe no servidor de desenvolvimento e nunca entra no build (o `verify.sh` confere).

Contas fictícias do mock (exemplos do contrato):

| E-mail | Senha | O que acontece |
| --- | --- | --- |
| `carla@ateliecarla.com.br` | `Portal2026` | Entra no portal |
| `helena@trigobom.example` | `TrigoBom2026` | Cadastro em análise (403) |
| `limite@…` | qualquer | Muitas tentativas (429) |
| `fora@…` | qualquer | Fora do ar (503) |

O link de recuperar senha, que iria por e-mail, aparece no terminal do `npm run dev`.

Início, agenda, vendas e detalhe da venda usam os exemplos do contrato (hoje = 25/11/2026) e, onde o contrato não tem exemplo, dados gerados pelo mock com as regras do contrato (taxa arredondada uma vez por venda, parcela n do crédito em data da venda + 30 × n dias, fora do fim de semana). Para ver os outros estados das telas, troque o cenário do mock no navegador:

- `http://localhost:5173/__mock/scenario?set=empty`: loja sem vendas;
- `?set=error`: as rotas do portal respondem erro;
- `?set=slow`: as rotas do portal demoram 4 segundos;
- `?set=normal`: volta ao normal.

Com o core rodando, aponte o portal para ele: `PORTAL_API_URL=http://localhost:8080 npm run dev`.

A sessão fica só no cookie `__Host-session` (`HttpOnly`), definido pelo core; o portal guarda o token CSRF em memória e não usa `localStorage`.

### Core

O core fica em `core/` (workspace Cargo, Rust 2024). Nesta etapa só existe `core/domain`: as regras de cálculo puras (taxa, parcelas, agenda, antecipação e extrato), sem IO nem banco. Dinheiro em centavos (`i64`), taxas em pontos-base, sem ponto flutuante.

```sh
cd core
cargo test
```

## Origem de código e recursos de terceiros

Ver [THIRD_PARTY.md](THIRD_PARTY.md).

## Licença

[MIT](LICENSE)
