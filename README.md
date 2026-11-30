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
- Vendas, por dia, com filtro por forma de pagamento
- Detalhe da venda, com bruto, taxa (comparada com a tabela vigente), líquido e parcelas
- Extrato, lançamento a lançamento
- Minhas taxas, com a tabela vigente e a anterior
- Antecipações feitas e minha conta
- Recuperar senha, ajuda, páginas de erro, termos de uso e política de privacidade (textos de exemplo)

Backoffice (em "Áreas: backoffice", na faixa do topo):

- Entrar, lista de lojistas com filtro e busca
- Página do lojista, com aprovar e recusar cadastro
- Novo lojista
- Tabela de taxas com versões e data de início
- Auditoria

A faixa no topo troca o cenário (loja com vendas, loja sem vendas, erro ao entrar e falha ao antecipar) e dá atalho para as páginas de erro.

Todos os dados são fictícios. O custo da antecipação é uma conta fixa só para o protótipo, e nenhuma operação envolve dinheiro real.

## Próximos passos

1. Acabamento do protótipo: busca e períodos, exportar extrato, tema escuro e navegação por teclado.
2. Desenvolver o portal em SolidJS, sobre um core em Rust que calcula parcelas e lançamentos. O portal só exibe o que o core projetou; ele não calcula valores.

## Origem de código e recursos de terceiros

Ver [THIRD_PARTY.md](THIRD_PARTY.md).

## Licença

[MIT](LICENSE)
