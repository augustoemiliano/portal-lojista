import { useNavigate } from "@solidjs/router";
import { createEffect, createMemo, createResource, createSignal, For, Match, on, onCleanup, Show, Switch } from "solid-js";
import { listSales, type PaymentMethod, type SalePage, type SalesPeriod, type SaleSummary } from "../api/portal";
import { Button } from "../components/Button";
import { EmptyState } from "../components/EmptyState";
import { Field } from "../components/Field";
import { DayRow, PayCell, RetryState } from "../components/PortalBits";
import { SegmentedControl } from "../components/SegmentedControl";
import { Skeleton } from "../components/Skeleton";
import { bp, dateDM, money, monthName, plural, saleLabel, saoPauloDay, timeHM, weekdayName } from "../lib/format";
import { onlyDigits } from "../lib/forms";
import { usePageTitle } from "../lib/title";
import { readable } from "../lib/resource";

type MethodFilter = "all" | PaymentMethod;
const PERIODS: { value: SalesPeriod; label: string }[] = [
  { value: "today", label: "Hoje" },
  { value: "last_7_days", label: "7 dias" },
  { value: "this_month", label: "Este mês" },
];
const METHODS: { value: MethodFilter; label: string }[] = [
  { value: "all", label: "Todas" },
  { value: "credit", label: "Crédito" },
  { value: "debit", label: "Débito" },
  { value: "pix", label: "Pix" },
];
const PAGE = 100;
const MAX_PAGES = 20;
const DAYS_STEP = 7;

/**
 * Loads every page of the period. Contract gap: /v1/sales has no date filter, so a day's
 * sales can only be shown once the pages that hold them are loaded.
 */
async function loadAll(period: SalesPeriod, method: MethodFilter, amount: string): Promise<SalePage> {
  const q = { period, payment_method: method === "all" ? undefined : method, amount: amount || undefined, limit: PAGE };
  const first = await listSales(q);
  const data = [...first.data];
  let cursor = first.next_cursor;
  for (let i = 1; cursor && i < MAX_PAGES; i++) {
    const next = await listSales({ ...q, cursor });
    data.push(...next.data);
    cursor = next.next_cursor;
  }
  return { ...first, data, next_cursor: cursor };
}

export function Sales() {
  usePageTitle("Vendas");
  const navigate = useNavigate();
  const [period, setPeriod] = createSignal<SalesPeriod>("today");
  const [method, setMethod] = createSignal<MethodFilter>("all");
  const [search, setSearch] = createSignal("");
  const [amount, setAmount] = createSignal("");
  const [open, setOpen] = createSignal<Set<string>>(new Set());
  const [shownDays, setShownDays] = createSignal(DAYS_STEP);

  // Search by amount: digits only, sent after a short pause.
  let timer: ReturnType<typeof setTimeout> | undefined;
  const onSearch = (value: string) => {
    setSearch(value);
    clearTimeout(timer);
    timer = setTimeout(() => setAmount(onlyDigits(value).slice(0, 12)), 300);
  };
  onCleanup(() => clearTimeout(timer));

  const [pageR, { refetch }] = createResource(
    () => ({ period: period(), method: method(), amount: amount() }),
    (q) => loadAll(q.period, q.method, q.amount),
  );
  const page = readable(pageR);
  createEffect(
    on([period, method, amount], () => {
      setOpen(new Set<string>());
      setShownDays(DAYS_STEP);
    }, { defer: true }),
  );

  const byDay = createMemo(() => {
    const map = new Map<string, SaleSummary[]>();
    for (const s of page()?.data ?? []) {
      const d = saoPauloDay(s.sold_at);
      map.set(d, [...(map.get(d) ?? []), s]);
    }
    return map;
  });
  const periodLabel = () => {
    const p = period();
    if (p === "today") return "Hoje";
    if (p === "last_7_days") return "Últimos 7 dias";
    const first = page()?.days[0]?.date;
    return first ? `${monthName(first)}, até hoje` : "Este mês";
  };
  const filtered = () => method() !== "all" || amount() !== "";
  const emptyTitle = () =>
    filtered()
      ? "Nenhuma venda com esse filtro"
      : ({ today: "Nenhuma venda hoje", last_7_days: "Nenhuma venda nos últimos 7 dias", this_month: "Nenhuma venda neste mês" } as const)[period()];
  const toggle = (date: string) => {
    const next = new Set(open());
    if (next.has(date)) next.delete(date);
    else next.add(date);
    setOpen(next);
  };
  const clearFilters = () => {
    setMethod("all");
    setPeriod("this_month");
    setSearch("");
    setAmount("");
    queueMicrotask(() => document.querySelector<HTMLInputElement>('[aria-label="Forma de pagamento"] input:checked')?.focus());
  };
  const showMore = () => {
    const firstHidden = page()?.days[shownDays()]?.date;
    setShownDays(shownDays() + DAYS_STEP);
    if (firstHidden) queueMicrotask(() => document.getElementById(`vdd-${firstHidden}`)?.focus());
  };
  const openSale = (id: string) => navigate(`/vendas/${encodeURIComponent(id)}`, { state: { from: "/vendas" } });

  const table = (rows: SaleSummary[], caption: string) => (
    <div class="tbl-wrap">
      <table class="tbl tbl-day tbl-vd">
        <caption class="sr-only">{caption}</caption>
        <thead>
          <tr>
            <th scope="col">Venda</th>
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
          <For each={rows}>
            {(s) => (
              <tr>
                <td>
                  <PayCell
                    brand={s.brand}
                    title={saleLabel(s.brand, s.payment_method, s.installment_count)}
                    sub={<span class="num">{timeHM(s.sold_at)}</span>}
                    onOpen={() => openSale(s.id)}
                  />
                </td>
                <td class="r num">{money(s.gross)}</td>
                <td class="r num muted">{`${money(s.fee)} (${bp(s.fee_bp)})`}</td>
                <td class="r num">{money(s.net)}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  );

  return (
    <>
      <div class="page-head">
        <div>
          <h1>Vendas</h1>
          <p>
            <Show when={page()} fallback={page.loading ? <Skeleton width="320px" /> : null}>
              {(p) => (
                <>{`${periodLabel()} · ${plural(p().summary.count, "venda", "vendas")} · ${money(p().summary.gross)} brutos · ${money(p().summary.net)} líquidos`}</>
              )}
            </Show>
          </p>
        </div>
      </div>

      <div class="filters">
        <SegmentedControl<SalesPeriod> label="Período" value={period()} onChange={setPeriod} options={PERIODS} />
        <SegmentedControl<MethodFilter> label="Forma de pagamento" value={method()} onChange={setMethod} options={METHODS} />
        <Field
          label="Buscar por valor"
          type="search"
          class="num"
          inputmode="decimal"
          autocomplete="off"
          placeholder="Ex.: 420,00"
          value={search()}
          onInput={(e) => onSearch(e.currentTarget.value)}
        />
      </div>

      <section class="block" aria-label="Lista de vendas" aria-busy={page.loading ? "true" : undefined}>
        <Switch>
          <Match when={page.error}>
            <RetryState error={page.error} onRetry={() => void refetch()} what="as vendas" />
          </Match>
          <Match when={page.loading && !page()}>
            <div class="block-body" style={{ "padding-top": "20px", display: "grid", gap: "12px" }} aria-label="Carregando as vendas">
              <For each={[1, 2, 3, 4, 5]}>{() => <Skeleton height="18px" />}</For>
            </div>
          </Match>
          <Match when={page()?.data.length === 0}>
            <EmptyState
              icon="card"
              title={emptyTitle()}
              description={
                filtered()
                  ? "Troque a forma de pagamento ou o período para ver outras vendas."
                  : "As vendas aparecem aqui em poucos segundos, com o valor bruto, a taxa e o líquido."
              }
              {...(filtered()
                ? {
                    action: (
                      <Button variant="outline" size="sm" onClick={clearFilters}>
                        Ver todas as vendas
                      </Button>
                    ),
                  }
                : {})}
            />
          </Match>
          <Match when={period() === "today" && page()}>{table(page()?.data ?? [], "Vendas de hoje")}</Match>
          <Match when={page()}>
            {(p) => (
              <div class="day-list">
                <For each={p().days.slice(0, shownDays())}>
                  {(d) => {
                    const isOpen = () => open().has(d.date) || amount() !== "";
                    return (
                      <>
                        <DayRow
                          id={`vdd-${d.date}`}
                          panelId={`vdp-${d.date}`}
                          class="day-row-sales"
                          open={isOpen()}
                          onToggle={() => toggle(d.date)}
                          name={weekdayName(d.date)}
                          date={dateDM(d.date)}
                          count={plural(d.count, "venda", "vendas")}
                          total={money(d.gross)}
                        />
                        <div class="day-panel" id={`vdp-${d.date}`} hidden={!isOpen()}>
                          <Show when={isOpen()}>{table(byDay().get(d.date) ?? [], `Vendas de ${dateDM(d.date)}`)}</Show>
                        </div>
                      </>
                    );
                  }}
                </For>
                <Show when={p().days.length > shownDays()}>
                  <button type="button" class="more" onClick={showMore}>
                    {`Mostrar dias anteriores (${p().days.length - shownDays()})`}
                  </button>
                </Show>
              </div>
            )}
          </Match>
        </Switch>
        <div class="block-foot">Bruto é o que o cliente pagou. Líquido é o que entra na sua conta, com a taxa já descontada.</div>
      </section>
    </>
  );
}
