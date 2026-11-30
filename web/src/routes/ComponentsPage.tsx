import { createSignal, type JSX } from "solid-js";
import { Badge } from "../components/Badge";
import { Block } from "../components/Block";
import { Button } from "../components/Button";
import { Dialog } from "../components/Dialog";
import { Drawer } from "../components/Drawer";
import { EmptyState } from "../components/EmptyState";
import { Field } from "../components/Field";
import { Icon } from "../components/Icon";
import { LogoMark } from "../components/Logo";
import { Menu } from "../components/Menu";
import { Popover } from "../components/Popover";
import { SegmentedControl } from "../components/SegmentedControl";
import { Skeleton } from "../components/Skeleton";
import { Table, type Column } from "../components/Table";
import { showToast } from "../components/Toast";
import { Tooltip } from "../components/Tooltip";
import { setTheme, theme, type Theme } from "../lib/theme";
import { usePageTitle } from "../lib/title";

/** Sample rows for the table preview. Plain text: the portal shows values, it never computes them. */
type SampleRow = { day: string; method: string; status: string; amount: string };
const SAMPLE_ROWS: SampleRow[] = [
  { day: "Seg, 30/11", method: "Crédito 3x", status: "Previsto", amount: "R$ 1.250,00" },
  { day: "Ter, 01/12", method: "Débito", status: "Pago", amount: "R$ 89,90" },
  { day: "Qua, 02/12", method: "Pix", status: "Pago", amount: "R$ 430,00" },
];
const COLUMNS: Column<SampleRow>[] = [
  { key: "day", header: "Dia", cell: (r) => r.day },
  { key: "method", header: "Forma", cell: (r) => r.method },
  { key: "status", header: "Situação", cell: (r) => <Badge tone={r.status === "Pago" ? "ok" : "today"}>{r.status}</Badge> },
  { key: "amount", header: "Líquido", align: "right", cell: (r) => <span class="num">{r.amount}</span> },
];

function Row(props: { label: string; children: JSX.Element }) {
  return (
    <div class="row">
      <span class="row-label">{props.label}</span>
      {props.children}
    </div>
  );
}

/** Dev-only gallery: every base component in every state, for visual review. */
export function ComponentsPage() {
  usePageTitle("Componentes");
  const [period, setPeriod] = createSignal<"7" | "30" | "90">("7");
  const [mode, setMode] = createSignal<"dia" | "parcela" | "data">("dia");
  const [dialogOpen, setDialogOpen] = createSignal(false);
  const [drawerOpen, setDrawerOpen] = createSignal(false);

  return (
    <div class="gallery">
      <div class="page-head">
        <div>
          <h1>Componentes</h1>
          <p>Cada componente em cada estado. Só aparece em desenvolvimento.</p>
        </div>
        <SegmentedControl<Theme>
          label="Tema"
          value={theme()}
          onChange={setTheme}
          options={[
            { value: "system", label: "Sistema" },
            { value: "light", label: "Claro" },
            { value: "dark", label: "Escuro" },
          ]}
        />
      </div>

      <Block title="Button" description="Primário, contorno e discreto; normal, hover, foco, desabilitado e carregando.">
        <Row label="Primário">
          <Button>Antecipar</Button>
          <Button class="forced-hover">Hover</Button>
          <Button class="forced-focus">Foco</Button>
          <Button disabled>Desabilitado</Button>
          <Button loading>Carregando</Button>
        </Row>
        <Row label="Contorno">
          <Button variant="outline">Exportar</Button>
          <Button variant="outline" class="forced-hover">
            Hover
          </Button>
          <Button variant="outline" class="forced-focus">
            Foco
          </Button>
          <Button variant="outline" disabled>
            Desabilitado
          </Button>
          <Button variant="outline" loading>
            Carregando
          </Button>
        </Row>
        <Row label="Discreto">
          <Button variant="ghost">Cancelar</Button>
          <Button variant="ghost" class="forced-hover">
            Hover
          </Button>
          <Button variant="ghost" disabled>
            Desabilitado
          </Button>
        </Row>
        <Row label="Tamanhos">
          <Button size="sm">Pequeno</Button>
          <Button>Médio</Button>
          <Button size="lg">Grande</Button>
        </Row>
        <Row label="Ícone">
          <button type="button" class="icon-btn" aria-label="Abrir menu">
            <Icon name="menu" />
          </button>
          <button type="button" class="icon-btn forced-hover" aria-label="Abrir menu (hover)">
            <Icon name="menu" />
          </button>
          <button type="button" class="icon-btn forced-focus" aria-label="Abrir menu (foco)">
            <Icon name="menu" />
          </button>
          <button type="button" class="icon-btn" aria-label="Abrir menu (desabilitado)" disabled>
            <Icon name="menu" />
          </button>
        </Row>
      </Block>

      <Block title="Field" description="Rótulo, campo, dica e erro.">
        <div class="grid-2">
          <Field label="E-mail" type="email" placeholder="voce@sualoja.com.br" autocomplete="email" />
          <Field label="Com dica" hint="Use o e-mail cadastrado na sua loja." placeholder="voce@sualoja.com.br" />
          <Field label="Hover" class="forced-hover" placeholder="Campo em hover" />
          <Field label="Foco" class="forced-focus" placeholder="Campo em foco" />
          <Field label="Com erro" value="carla@" error="Digite um e-mail completo, como voce@sualoja.com.br." />
          <Field label="Desabilitado" value="12.345.678/0001-90" disabled />
        </div>
      </Block>

      <Block title="Badge">
        <Row label="Tons">
          <Badge>Neutro</Badge>
          <Badge tone="ok">Pago</Badge>
          <Badge tone="warn">Em análise</Badge>
          <Badge tone="danger">Recusado</Badge>
          <Badge tone="today">Hoje</Badge>
          <Badge tone="muted">Simulado</Badge>
        </Row>
      </Block>

      <div class="grid-2">
        <Block
          title="Block"
          description="Cabeçalho, ações e rodapé."
          actions={
            <Button variant="outline" size="sm">
              Ação
            </Button>
          }
          footer="Rodapé do bloco, para notas curtas."
        >
          <p class="muted">Conteúdo do bloco.</p>
        </Block>
        <Block title="EmptyState" padded={false}>
          <EmptyState
            title="Nenhuma venda no período"
            description="Quando houver vendas, elas aparecem aqui por dia."
            action={
              <Button variant="outline" size="sm">
                Mudar período
              </Button>
            }
          />
        </Block>
      </div>

      <Block title="Table" description="Com linhas, carregando e vazia." padded={false}>
        <Table caption="Exemplo com linhas" columns={COLUMNS} rows={SAMPLE_ROWS} />
      </Block>
      <div class="grid-2">
        <Block title="Table carregando" padded={false}>
          <Table caption="Exemplo carregando" columns={COLUMNS} rows={[]} loading />
        </Block>
        <Block title="Table vazia" padded={false}>
          <Table
            caption="Exemplo vazio"
            columns={COLUMNS}
            rows={[]}
            emptyTitle="Nada para mostrar"
            emptyDescription="Não há lançamentos neste período."
          />
        </Block>
      </div>

      <Block title="SegmentedControl" description="Rádios nativos. Setas, Home e End mudam a opção.">
        <Row label="Normal">
          <SegmentedControl
            label="Período"
            value={period()}
            onChange={setPeriod}
            options={[
              { value: "7", label: "7 dias" },
              { value: "30", label: "30 dias" },
              { value: "90", label: "90 dias" },
            ]}
          />
        </Row>
        <Row label="Com desabilitada">
          <SegmentedControl
            label="Antecipar por"
            value={mode()}
            onChange={setMode}
            options={[
              { value: "dia", label: "Por dia" },
              { value: "parcela", label: "Por parcela", disabled: true },
              { value: "data", label: "Até uma data" },
            ]}
          />
        </Row>
      </Block>

      <Block title="Skeleton" description="Enquanto carrega.">
        <div aria-busy="true" aria-label="Carregando exemplo" style={{ display: "flex", "flex-direction": "column", gap: "8px" }}>
          <Skeleton width="40%" height="20px" />
          <Skeleton width="70%" />
          <Skeleton width="55%" />
        </div>
      </Block>

      <Block title="Camada de topo" description="Diálogo, gaveta, aviso, dica, menu e popover.">
        <Row label="Diálogo">
          <Button variant="outline" onClick={() => setDialogOpen(true)}>
            Abrir diálogo
          </Button>
        </Row>
        <Row label="Gaveta">
          <Button variant="outline" onClick={() => setDrawerOpen(true)}>
            Abrir gaveta
          </Button>
        </Row>
        <Row label="Aviso">
          <Button variant="outline" onClick={() => showToast("Extrato copiado.")}>
            Mostrar aviso
          </Button>
        </Row>
        <Row label="Dica">
          <Tooltip text="Baixa o extrato do período em CSV.">
            {(t) => (
              <Button variant="outline" {...t}>
                Exportar
              </Button>
            )}
          </Tooltip>
          <Tooltip text="A taxa vem da tabela vigente na data da venda.">
            {(t) => (
              <button type="button" class="icon-btn" aria-label="Sobre a taxa" {...t}>
                <Icon name="info" />
              </button>
            )}
          </Tooltip>
        </Row>
        <Row label="Menu">
          <Menu
            head={
              <>
                <b>Exportar</b>Escolha o formato
              </>
            }
            items={[
              { label: "Baixar CSV", icon: "list", onSelect: () => showToast("CSV escolhido.") },
              { label: "Copiar", icon: "check", onSelect: () => showToast("Copiar escolhido.") },
              { label: "PDF (em breve)", icon: "card", disabled: true, onSelect: () => undefined },
            ]}
            trigger={(t) => (
              <Button variant="outline" {...t}>
                Ações
                <Icon name="chevron" class="ico ico-down" />
              </Button>
            )}
          />
        </Row>
        <Row label="Popover">
          <Popover
            title="O que é antecipação?"
            trigger={(t) => (
              <Button variant="outline" {...t}>
                <Icon name="help" />O que é?
              </Button>
            )}
          >
            <p>Receber hoje parcelas que cairiam depois. O custo aparece antes de você confirmar.</p>
          </Popover>
        </Row>
      </Block>

      <Dialog
        open={dialogOpen()}
        onClose={() => setDialogOpen(false)}
        title="Confirmar antecipação?"
        description={<p>Esta é uma prévia do diálogo. Nada será enviado.</p>}
        actions={
          <>
            <Button variant="outline" autofocus onClick={() => setDialogOpen(false)}>
              Cancelar
            </Button>
            <Button onClick={() => setDialogOpen(false)}>Confirmar</Button>
          </>
        }
      />
      <Drawer
        open={drawerOpen()}
        onClose={() => setDrawerOpen(false)}
        label="Gaveta de exemplo"
        head={
          <span class="logo logo-sm">
            <LogoMark />
          </span>
        }
      >
        <p class="muted" style={{ padding: "0 8px" }}>
          A gaveta do menu no celular. Esc, clique fora ou o X fecham.
        </p>
      </Drawer>
    </div>
  );
}
