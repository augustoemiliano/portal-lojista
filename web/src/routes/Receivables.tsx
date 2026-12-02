import { A, useNavigate, useSearchParams } from "@solidjs/router";
import { createEffect, createResource, createSignal, For, Match, on, Show, Switch } from "solid-js";
import { getHome, listReceivables, type InstallmentStatus } from "../api/portal";
import { Badge } from "../components/Badge";
import { Button } from "../components/Button";
import { EmptyState } from "../components/EmptyState";
import { Icon } from "../components/Icon";
import { DayRow, PayCell, RetryState } from "../components/PortalBits";
import { SegmentedControl } from "../components/SegmentedControl";
import { Skeleton } from "../components/Skeleton";
import { BRAND_NAME, DAY_STATUS, dateDM, installmentLabel, money, plural, rangeLabel, weekdayName } from "../lib/format";
import { usePageTitle } from "../lib/title";
import { readable } from "../lib/resource";

type Filter = "all" | InstallmentStatus;
const FILTERS: { value: Filter; label: string }[] = [
  { value: "all", label: "Todos" },
  { value: "received", label: "Recebido" },
  { value: "expected", label: "Previsto" },
  { value: "anticipated", label: "Antecipado" },
];
const METHOD_WORD = { credit: "crédito", debit: "débito", pix: "pix" } as const;
const ISO_DAY = /^\d{4}-\d{2}-\d{2}$/;

/**
 * Friday of the week that starts on `monday`.
 * Contract gap: GET /v1/receivables requires `to`, but the response only gives
 * `previous_from` / `next_from`. Until it also gives the matching `to` (or makes `to`
 * optional), the portal builds the query window here. It never shows this date.
 */
export function fridayOf(monday: string) {
  const d = new Date(`${monday}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() + 4);
  return d.toISOString().slice(0, 10);
}

export function Receivables() {
  usePageTitle("Agenda de recebíveis");
  const navigate = useNavigate();
  const [params, setParams] = useSearchParams<{ semana?: string }>();
  const [filter, setFilter] = createSignal<Filter>("all");
  // Compact by default: one line per day, details on demand.
  const [open, setOpen] = createSignal<Set<string>>(new Set());

  // Without ?semana=, start on the week the core reports as current (GET /v1/home).
  const [homeR] = createResource(() => (ISO_DAY.test(params.semana ?? "") ? null : true), getHome);
  const home = readable(homeR);
  const from = () => (ISO_DAY.test(params.semana ?? "") ? (params.semana as string) : home()?.week.from);
  const to = () => (ISO_DAY.test(params.semana ?? "") ? fridayOf(params.semana as string) : home()?.week.to);

  const [weekR, { refetch }] = createResource(
    () => {
      const f = from();
      const t = to();
      return f && t ? { from: f, to: t, status: filter() } : null;
    },
    (q) => listReceivables(q.from, q.to, q.status === "all" ? undefined : q.status),
  );
  const week = readable(weekR);

  createEffect(on([from, filter], () => setOpen(new Set<string>()), { defer: true }));

  const toggle = (date: string) => {
    const next = new Set(open());
    if (next.has(date)) next.delete(date);
    else next.add(date);
    setOpen(next);
  };
  const goWeek = (monday: string | null | undefined, keepFocusOn: "prev" | "next") => {
    if (!monday) return;
    setParams({ semana: monday });
    queueMicrotask(() => document.getElementById(keepFocusOn === "prev" ? "ag-prev" : "ag-next")?.focus());
  };
  const openSale = (id: string) => navigate(`/vendas/${encodeURIComponent(id)}`, { state: { from: "/agenda" } });
  const loading = () => (home.loading || week.loading) && !week();
  const failed = () => home.error ?? week.error;

  return (
    <>
      <div class="page-head">
        <div>
          <h1>Agenda de recebíveis</h1>
          <p>
            <Show when={week()} fallback={loading() ? <Skeleton width="280px" /> : null}>
              {(w) => <>{`${rangeLabel(w().from, w().to)} · ${money(w().total_net)} líquidos`}</>}
            </Show>
          </p>
        </div>
        <div class="pager">
          <Button
            variant="outline"
            size="sm"
            id="ag-prev"
            disabled={!week()?.previous_from}
            onClick={() => goWeek(week()?.previous_from, week()?.previous_from ? "prev" : "next")}
          >
            <Icon name="chevron" class="ico flip" />
            Semana anterior
          </Button>
          <Button variant="outline" size="sm" id="ag-next" disabled={!week()?.next_from} onClick={() => goWeek(week()?.next_from, "next")}>
            Próxima semana
            <Icon name="chevron" />
          </Button>
        </div>
      </div>

      <SegmentedControl<Filter> label="Filtrar por situação" value={filter()} onChange={setFilter} options={FILTERS} />

      <section class="block" aria-label="Recebimentos por dia" aria-busy={loading() ? "true" : undefined}>
        <Switch>
          <Match when={failed()}>
            <RetryState error={failed()} onRetry={() => void refetch()} what="a agenda" />
          </Match>
          <Match when={loading()}>
            <div class="day-list" aria-label="Carregando a agenda">
              <For each={[1, 2, 3, 4, 5]}>
                {() => (
                  <div class="day-row" aria-hidden="true">
                    <span />
                    <span class="day-nm">
                      <Skeleton width="140px" />
                    </span>
                    <span class="day-tt">
                      <Skeleton width="90px" />
                    </span>
                  </div>
                )}
              </For>
            </div>
          </Match>
          <Match when={week()?.days.length === 0}>
            <EmptyState
              icon="calendar"
              title={filter() === "anticipated" ? "Nenhuma parcela antecipada nesta semana" : "Nenhum recebimento nesta semana"}
              description={
                filter() === "anticipated"
                  ? "Quando você antecipar parcelas, elas aparecem aqui com o custo cobrado."
                  : "Quando a loja vender no cartão, cada parcela aparece aqui com a data em que será paga."
              }
              {...(filter() === "anticipated"
                ? {
                    action: (
                      <A class="btn btn-outline btn-sm" href="/antecipacao">
                        Simular antecipação
                      </A>
                    ),
                  }
                : {})}
            />
          </Match>
          <Match when={week()}>
            {(w) => (
              <div class="day-list">
                <For each={w().days}>
                  {(d) => {
                    const count = () => d.installments.length + d.anticipations.length;
                    const isOpen = () => open().has(d.date);
                    return (
                      <>
                        <DayRow
                          id={`ag-${d.date}`}
                          panelId={`ag-p-${d.date}`}
                          open={isOpen()}
                          onToggle={() => toggle(d.date)}
                          name={weekdayName(d.date)}
                          date={dateDM(d.date)}
                          badge={<Badge tone={DAY_STATUS[d.status].tone}>{DAY_STATUS[d.status].label}</Badge>}
                          count={plural(count(), "parcela", "parcelas")}
                          total={money(d.total_net)}
                        />
                        <div class="day-panel" id={`ag-p-${d.date}`} hidden={!isOpen()}>
                          <Show when={isOpen()}>
                            <div class="tbl-wrap">
                              <table class="tbl tbl-day tbl-ag">
                                <caption class="sr-only">{`Parcelas de ${weekdayName(d.date)}, ${dateDM(d.date)}`}</caption>
                                <thead>
                                  <tr>
                                    <th scope="col">Venda</th>
                                    <th scope="col">Parcela</th>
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
                                  <For each={d.installments}>
                                    {(it) => (
                                      <tr>
                                        <td>
                                          <PayCell
                                            brand={it.brand}
                                            title={`${BRAND_NAME[it.brand]} ${METHOD_WORD[it.payment_method]}`}
                                            sub={`Venda de ${dateDM(it.sale_date)} · ${money(it.sale_gross)}`}
                                            onOpen={() => openSale(it.sale_id)}
                                          />
                                        </td>
                                        <td class="muted">
                                          <Show when={it.status === "anticipated"} fallback={installmentLabel(it.number, it.installment_count)}>
                                            <Badge tone="muted">Antecipado</Badge>
                                          </Show>
                                        </td>
                                        <td class="r num">{money(it.gross)}</td>
                                        <td class="r num muted">{money(it.fee)}</td>
                                        <td class="r num">{money(it.net)}</td>
                                      </tr>
                                    )}
                                  </For>
                                  <For each={d.anticipations}>
                                    {(a) => (
                                      <tr>
                                        <td>
                                          <span class="pay">
                                            <span class="chip" aria-hidden="true">
                                              ANT
                                            </span>
                                            <span class="two-line">
                                              <b>{`Antecipação de ${plural(a.installment_count, "parcela", "parcelas")}`}</b>
                                              <span>Crédito na conta neste dia</span>
                                            </span>
                                          </span>
                                        </td>
                                        <td class="muted">
                                          <Badge tone="muted">Antecipado</Badge>
                                        </td>
                                        <td class="r num">{money(a.face_value)}</td>
                                        <td class="r num muted">{money(a.cost)}</td>
                                        <td class="r num">{money(a.net)}</td>
                                      </tr>
                                    )}
                                  </For>
                                </tbody>
                              </table>
                            </div>
                          </Show>
                        </div>
                      </>
                    );
                  }}
                </For>
              </div>
            )}
          </Match>
        </Switch>
        <div class="block-foot">Valores líquidos, com a taxa já descontada. Parcelas previstas podem ser antecipadas.</div>
      </section>
    </>
  );
}
