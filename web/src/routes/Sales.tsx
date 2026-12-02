import { useNavigate } from "@solidjs/router";
import { createEffect, createResource, createSignal, For, Match, on, onCleanup, Show, Switch, type JSX } from "solid-js";
import { ApiError } from "../api/client";
import { listSales, type PaymentMethod, type SalePage, type SalesPeriod, type SalesQuery, type SaleSummary } from "../api/portal";
import { Button } from "../components/Button";
import { EmptyState } from "../components/EmptyState";
import { Field } from "../components/Field";
import { DayRow, PayCell, RetryState } from "../components/PortalBits";
import { SegmentedControl } from "../components/SegmentedControl";
import { Skeleton } from "../components/Skeleton";
import { bp, dateDM, money, monthName, plural, saleLabel, timeHM, weekdayName } from "../lib/format";
import { onlyDigits } from "../lib/forms";
import { usePageTitle } from "../lib/title";
import { readable } from "../lib/resource";

type MethodFilter = "all" | PaymentMethod;
const periodOptions = (today: string | undefined): { value: SalesPeriod; label: string }[] => [
  { value: "today", label: "Hoje" },
  { value: "last_7_days", label: "7 dias" },
  // The month's name comes from the core's `today` (shown once the first page arrives).
  { value: "this_month", label: today ? monthName(today) : "Mês" },
];
const METHODS: { value: MethodFilter; label: string }[] = [
  { value: "all", label: "Todas" },
  { value: "credit", label: "Crédito" },
  { value: "debit", label: "Débito" },
  { value: "pix", label: "Pix" },
];
const PAGE = 50;
const DAYS_STEP = 7;

type RowsProps = {
  query: SalesQuery;
  /** First page already loaded by the caller (the "today" list); otherwise it is fetched here. */
  initial?: SalePage;
  caption: string;
  table: (rows: SaleSummary[], caption: string) => JSX.Element;
};

/** Sales of one query (a day, or today), a page at a time with "Mostrar mais vendas". */
function SalesRows(props: RowsProps) {
  const [first, { refetch }] = createResource(
    // A text key: the query object is rebuilt on every read, the key only when it really changes.
    () => (props.initial ? null : JSON.stringify(props.query)),
    (key) => listSales({ ...(JSON.parse(key) as SalesQuery), limit: PAGE }),
  );
  const firstPage = readable(first);
  const [more, setMore] = createSignal<SaleSummary[]>([]);
  const [cursor, setCursor] = createSignal<string | null | undefined>(undefined);
  const [busy, setBusy] = createSignal(false);
  const [moreError, setMoreError] = createSignal<unknown>(null);
  const base = () => props.initial ?? firstPage();
  const nextCursor = () => (cursor() === undefined ? base()?.next_cursor ?? null : cursor());
  const loadMore = async () => {
    const c = nextCursor();
    if (!c) return;
    setBusy(true);
    setMoreError(null);
    try {
      const page = await listSales({ ...props.query, cursor: c, limit: PAGE });
      setMore([...more(), ...page.data]);
      setCursor(page.next_cursor);
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
      setMoreError(err);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Switch>
      <Match when={firstPage.error}>
        <RetryState error={firstPage.error} onRetry={() => void refetch()} what="as vendas do dia" />
      </Match>
      <Match when={!base()}>
        <div class="block-body" style={{ "padding-top": "16px", display: "grid", gap: "10px" }} aria-busy="true" aria-label="Carregando as vendas do dia">
          <Skeleton height="16px" />
          <Skeleton height="16px" />
        </div>
      </Match>
      <Match when={base()}>
        {(p) => (
          <>
            {props.table([...p().data, ...more()], props.caption)}
            <Show when={moreError()}>
              <RetryState error={moreError()} onRetry={() => void loadMore()} what="mais vendas" />
            </Show>
            <Show when={nextCursor() && !moreError()}>
              <button type="button" class="more" disabled={busy()} onClick={() => void loadMore()}>
                {busy() ? "Carregando…" : "Mostrar mais vendas"}
              </button>
            </Show>
          </>
        )}
      </Match>
    </Switch>
  );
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

  const filters = () => ({ payment_method: method() === "all" ? undefined : (method() as PaymentMethod), amount: amount() || undefined });
  const [pageR, { refetch }] = createResource(
    () => ({ period: period(), ...filters() }),
    (q) => listSales({ ...q, limit: PAGE }),
  );
  const page = readable(pageR);
  createEffect(
    on([period, method, amount], () => {
      setOpen(new Set<string>());
      setShownDays(DAYS_STEP);
    }, { defer: true }),
  );

  // Remembered across reloads of the list, so the month tab keeps its name while loading.
  const [today, setToday] = createSignal<string | undefined>(undefined);
  createEffect(() => {
    const t = page()?.today;
    if (t) setToday(t);
  });
  const periodLabel = (p: SalePage) =>
    period() === "today" ? "Hoje" : period() === "last_7_days" ? "Últimos 7 dias" : `${monthName(p.period.from)}, até hoje`;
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
            <Show when={!page.loading && page()} fallback={page.loading ? <Skeleton width="320px" /> : null}>
              {(p) => (
                <>{`${periodLabel(p())} · ${plural(p().summary.count, "venda", "vendas")} · ${money(p().summary.gross)} brutos · ${money(p().summary.net)} líquidos`}</>
              )}
            </Show>
          </p>
        </div>
      </div>

      <div class="filters">
        <SegmentedControl<SalesPeriod> label="Período" value={period()} onChange={setPeriod} options={periodOptions(today())} />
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
          {/* Any reload (first load or a new filter) shows the skeleton, never the previous list under the new label. */}
          <Match when={page.loading}>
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
          <Match when={period() === "today" && page()}>
            {(p) => (
              <SalesRows query={{ period: "today", ...filters() }} initial={p()} caption="Vendas de hoje" table={table} />
            )}
          </Match>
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
                          name={d.date === p().today ? "Hoje" : weekdayName(d.date)}
                          date={dateDM(d.date)}
                          count={plural(d.count, "venda", "vendas")}
                          total={money(d.gross)}
                        />
                        <div class="day-panel" id={`vdp-${d.date}`} hidden={!isOpen()}>
                          <Show when={isOpen()}>
                            <SalesRows query={{ from: d.date, to: d.date, ...filters() }} caption={`Vendas de ${dateDM(d.date)}`} table={table} />
                          </Show>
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
