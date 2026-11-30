import { Block } from "../components/Block";
import { EmptyState } from "../components/EmptyState";
import { usePageTitle } from "../lib/title";

/** Placeholder for a portal screen that is not built yet. */
export function UnderConstruction(props: { title: string; lede: string }) {
  usePageTitle(props.title);
  return (
    <>
      <div class="page-head">
        <div>
          <h1>{props.title}</h1>
          <p>{props.lede}</p>
        </div>
      </div>
      <Block label={props.title} padded={false}>
        <EmptyState
          icon="tools"
          title="Em construção"
          description="Esta tela ainda não foi desenvolvida. O desenho dela está no protótipo."
        />
      </Block>
    </>
  );
}

export const LOJISTA_SCREENS = [
  { path: "/inicio", title: "Início", lede: "Recebimentos da semana, vendas do dia e o que dá para antecipar." },
  { path: "/agenda", title: "Agenda de recebíveis", lede: "Quanto entra na conta, por dia e por parcela." },
  { path: "/vendas", title: "Vendas", lede: "Vendas por dia, com período, forma de pagamento e busca." },
  { path: "/antecipacao", title: "Antecipação", lede: "Escolha o que antecipar e veja o custo antes de confirmar." },
  { path: "/extrato", title: "Extrato", lede: "Cada lançamento da conta, com exportação." },
  { path: "/taxas", title: "Minhas taxas", lede: "A tabela vigente, a anterior e quanto você recebe por venda." },
  { path: "/conta", title: "Minha conta", lede: "Dados da loja, conta bancária e senha." },
  { path: "/ajuda", title: "Ajuda", lede: "Perguntas frequentes e como falar com o atendimento." },
] as const;
