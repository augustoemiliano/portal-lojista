import { A, useLocation, useParams } from "@solidjs/router";
import { createEffect, createResource, For, Match, Show, Switch } from "solid-js";
import { ApiError } from "../api/client";
import { getSale, type SaleDetail as Sale } from "../api/portal";
import { Badge, type BadgeTone } from "../components/Badge";
import { EmptyState } from "../components/EmptyState";
import { Icon } from "../components/Icon";
import { RetryState } from "../components/PortalBits";
import { Skeleton } from "../components/Skeleton";
import {
  BRAND_NAME,
  bp,
  dateDM,
  dateDMY,
  dateDMYY,
  INSTALLMENT_STATUS,
  installmentLabel,
  methodLabel,
  money,
  timeHM,
} from "../lib/format";
import { usePageTitle } from "../lib/title";
import { readable } from "../lib/resource";
import { safeReturnPath } from "./StatusPages";

const BACK: Record<string, string> = { "/inicio": "Início", "/agenda": "Agenda de recebíveis", "/vendas": "Vendas" };

const SALE_STATUS: Record<Sale["status"], { label: string; tone: BadgeTone }> = {
  expected: { label: "A receber", tone: "neutral" },
  partially_received: { label: "Parte recebida", tone: "today" },
  received: { label: "Recebida", tone: "ok" },
  anticipated: { label: "Antecipada", tone: "muted" },
};

/** "Venda de hoje" or "Venda de 30/05", from the core's is_today and sale_date. */
const saleTitle = (s: Sale) => (s.is_today ? "Venda de hoje" : `Venda de ${dateDM(s.sale_date)}`);

const kind = (s: Sale) => (s.payment_method === "pix" ? "Pix" : `${BRAND_NAME[s.brand]} ${methodLabel(s.payment_method, s.installment_count).toLowerCase()}`);

function tableLine(s: Sale) {
  const v = s.rate_table_version;
  const when = v.effective_to ? `de ${dateDMY(v.effective_from)} a ${dateDMY(v.effective_to)}` : `vigente desde ${dateDMY(v.effective_from)}`;
  return `Tabela ${v.rate_table_name}, ${when}: ${bp(s.fee_bp)} para ${methodLabel(s.payment_method, s.installment_count).toLowerCase()}`;
}

export function SaleDetail() {
  const params = useParams<{ id: string }>();
  const location = useLocation<{ from?: string }>();
  const back = () => {
    // Opened from a link inside the portal: go back there; opened directly: go to Vendas.
    const path = location.state?.from ? safeReturnPath(location.state.from) : "/vendas";
    return BACK[path] ? path : "/vendas";
  };
  const [saleR, { refetch }] = createResource(() => params.id, getSale);
  const sale = readable(saleR);
  const notFound = () => sale.error instanceof ApiError && sale.error.status === 404;
  usePageTitle("Venda");
  createEffect(() => {
    const s = sale();
    if (s) document.title = `${saleTitle(s)} · Portal do Lojista`;
  });
  let heading: HTMLHeadingElement | undefined;
  createEffect(() => {
    if (sale()) queueMicrotask(() => heading?.focus());
  });

  const received = () => sale()?.installments.filter((i) => i.status === "received").length ?? 0;

  return (
    <Switch>
      <Match when={notFound()}>
        <section class="block">
          <EmptyState
            icon="card"
            title="Venda não encontrada"
            description="Abra uma venda pela agenda de recebíveis ou pelo extrato."
            action={
              <A class="btn btn-outline btn-sm" href="/agenda">
                Ir para a agenda
              </A>
            }
          />
        </section>
      </Match>
      <Match when={sale.error}>
        <section class="block">
          <RetryState error={sale.error} onRetry={() => void refetch()} what="a venda" />
        </section>
      </Match>
      <Match when={sale.loading && !sale()}>
        <div class="page-head" aria-busy="true" aria-label="Carregando a venda">
          <div style={{ display: "grid", gap: "8px", width: "min(420px, 100%)" }}>
            <Skeleton width="40%" />
            <Skeleton width="80%" height="28px" />
            <Skeleton width="60%" />
          </div>
        </div>
        <section class="block trio" aria-hidden="true">
          <For each={[1, 2, 3]}>
            {() => (
              <div>
                <Skeleton width="40%" />
                <Skeleton width="70%" height="24px" />
              </div>
            )}
          </For>
        </section>
        <section class="block" aria-hidden="true">
          <div class="block-body" style={{ "padding-top": "20px", display: "grid", gap: "12px" }}>
            <Skeleton height="16px" />
            <Skeleton height="16px" />
            <Skeleton height="16px" />
          </div>
        </section>
      </Match>
      <Match when={sale()}>
        {(s) => (
          <>
            <div class="page-head">
              <div class="crumbs">
                <A class="icon-btn" href={back()} aria-label={`Voltar para ${BACK[back()]}`}>
                  <Icon name="chevron" class="ico flip" />
                </A>
                <div style={{ "min-width": "0" }}>
                  <p class="muted from">{BACK[back()]}</p>
                  <h1 ref={heading} tabindex="-1">
                    {`${saleTitle(s())}, ${timeHM(s().sold_at)}`}
                  </h1>
                  <p>{`${kind(s())} · ${dateDMY(s().sale_date)}, ${timeHM(s().sold_at)}`}</p>
                </div>
              </div>
              {/* Every sale the API lists is approved; the second badge is the receivables status. */}
              <span class="badges">
                <Badge tone="ok">Aprovada</Badge>
                <Badge tone={SALE_STATUS[s().status].tone}>{SALE_STATUS[s().status].label}</Badge>
              </span>
            </div>

            <section class="block trio" aria-label="Valores da venda">
              <div>
                <span class="k">Bruto</span>
                <span class="v fig">{money(s().gross)}</span>
                <span class="s">Valor que o cliente pagou</span>
              </div>
              <div>
                <span class="k">Taxa</span>
                <span class="v fig">{money(s().fee)}</span>
                <span class="s">{`${bp(s().fee_bp)} do valor bruto`}</span>
                <span class="s">{tableLine(s())}</span>
                <Show when={s().current_fee_bp !== s().fee_bp}>
                  <span class="s">{`Hoje a sua tabela cobra ${bp(s().current_fee_bp)}. Vendas antigas mantêm a taxa da data da venda.`}</span>
                </Show>
                <Badge tone={s().fee_matches_table ? "ok" : "warn"}>{s().fee_matches_table ? "Confere com a tabela" : "Não confere com a tabela"}</Badge>
                <A class="link" href="/taxas">
                  Ver minhas taxas
                </A>
              </div>
              <div>
                <span class="k">Líquido</span>
                <span class="v fig">{money(s().net)}</span>
                <span class="s">Valor que entra na sua conta</span>
              </div>
            </section>

            <section class="block" aria-labelledby="venda-parc-t">
              <div class="block-head">
                <div>
                  <h2 id="venda-parc-t">Parcelas</h2>
                  <p class="sub">
                    {s().installments.length === 1 ? "Pagamento em uma vez" : `${received()} de ${s().installments.length} recebidas`}
                  </p>
                </div>
              </div>
              <div class="tbl-wrap">
                <table class="tbl tbl-venda" aria-labelledby="venda-parc-t">
                  <thead>
                    <tr>
                      <th scope="col">Parcela</th>
                      <th scope="col">Data</th>
                      <th scope="col">Situação</th>
                      <th scope="col" class="r">
                        Bruto
                      </th>
                      <th scope="col" class="r">
                        Taxa
                      </th>
                      <th scope="col" class="r">
                        Líquido
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    <For each={s().installments}>
                      {(i) => (
                        <tr>
                          <td>{installmentLabel(i.number, s().installment_count)}</td>
                          <td class="num">{dateDMYY(i.due_date)}</td>
                          <td>
                            <Badge tone={INSTALLMENT_STATUS[i.status].tone}>{INSTALLMENT_STATUS[i.status].label}</Badge>
                          </td>
                          <td class="r num">{money(i.gross)}</td>
                          <td class="r num muted">{money(i.fee)}</td>
                          <td class="r num">{money(i.net)}</td>
                        </tr>
                      )}
                    </For>
                  </tbody>
                </table>
              </div>
              <div class="block-foot foot-row">
                <span>{s().remainder_in_first_installment ? "A divisão não é exata: a diferença de centavos fica na 1ª parcela." : ""}</span>
                <Show when={s().has_ledger_entries} fallback={<span>Esta venda ainda não tem lançamentos no extrato.</span>}>
                  <A class="link" href="/extrato">
                    Ver lançamentos desta venda no extrato
                  </A>
                </Show>
              </div>
            </section>
          </>
        )}
      </Match>
    </Switch>
  );
}
