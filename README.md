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

Nesta etapa as telas do lojista são rotas vazias, marcadas "em construção". O portal não calcula valores: só mostra o que o core devolver.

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
