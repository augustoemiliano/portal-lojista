import { A, useNavigate } from "@solidjs/router";
import { createMemo, createResource, createSignal, For, Match, Show, Switch } from "solid-js";
import { getHome, listReceivables, listSales, type HomeSummary } from "../api/portal";
import { Badge } from "../components/Badge";
import { EmptyState } from "../components/EmptyState";
import { Icon } from "../components/Icon";
import { Delta, PayCell, RetryState } from "../components/PortalBits";
import { Skeleton } from "../components/Skeleton";
import {
  bp,
  bpChange,
  DAY_STATUS,
  dateDM,
  installmentLabel,
  longDate,
  money,
  moneyShort,
  monthName,
  plural,
  rangeLabel,
  saleLabel,
  timeHM,
  weekdayName,
  weekdayShort,
  BRAND_NAME,
} from "../lib/format";
import { maskCnpj } from "../lib/forms";
import { me } from "../lib/session";
import { usePageTitle } from "../lib/title";
import { readable } from "../lib/resource";

const KIND: Record<HomeSummary["week"]["by_kind"][number]["kind"], { label: string; when: string; cls: string }> = {
  credit_installments: { label: "Crédito parcelado", when: "Uma parcela a cada 30 dias", cls: "t-1" },
  credit_one_shot: { label: "Crédito à vista", when: "30 dias depois da venda", cls: "t-2" },
  debit: { label: "Débito", when: "No dia útil seguinte", cls: "t-3" },
  pix: { label: "Pix", when: "Na hora", cls: "t-5" },
  anticipation: { label: "Antecipação", when: "Recebida no dia da antecipação", cls: "t-4" },
};

/** Chart top: steps of R$ 2.500,00, like the prototype. Only sets bar heights. */
const STEP = 250000;
const THOUSANDS = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 });
/** Axis label: cents → "1 mil" (thousands of reais). */
const thousands = (cents: number) => `${THOUSANDS.format(cents / 100000)} mil`;
const METHOD_WORD = { credit: "crédito", debit: "débito", pix: "pix" } as const;

function greeting() {
  const h = new Date().getHours();
  return h < 12 ? "Bom dia" : h < 18 ? "Boa tarde" : "Boa noite";
}

/** Sparkline path for the month's daily gross (drawing only). */
function sparkPath(values: number[], w = 240, h = 44) {
  if (values.length < 2) return null;
  const max = Math.max(...values);
  const min = Math.min(...values) * 0.8;
  const span = max - min || 1;
  const pts = values.map((v, i) => [4 + (i / (values.length - 1)) * (w - 8), h - 5 - ((v - min) / span) * (h - 12)] as const);
  const line = pts.map((p, i) => `${i ? "L" : "M"}${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join(" ");
  const last = pts[pts.length - 1] ?? [0, 0];
  const first = pts[0] ?? [0, 0];
  return { line, area: `${line} L${last[0].toFixed(1)} ${h} L${first[0].toFixed(1)} ${h} Z`, dot: last, w, h };
}

export function Home() {
  usePageTitle("Início");
  const navigate = useNavigate();
  const [homeR, { refetch }] = createResource(getHome);
  const home = readable(homeR);
  const [selected, setSelected] = createSignal<string | null>(null);
  const week = () => home()?.week;

  const [daysR, daysCtl] = createResource(
    () => week() && { from: week()!.from, to: week()!.to },
    (w) => listReceivables({ from: w.from, to: w.to }),
  );
  const days = readable(daysR);
  const [salesR, salesCtl] = createResource(() => listSales({ period: "today", limit: 5 }));
  const sales = readable(salesR);

  const selectedDay = createMemo(() => {
    const w = week();
    if (!w) return null;
    const key = selected() ?? (w.days.find((d) => d.status === "today") ?? w.days[0])?.date ?? null;
    return w.days.find((d) => d.date === key) ?? null;
  });
  const dayInstallments = () => days()?.days.find((d) => d.date === selectedDay()?.date)?.installments ?? [];
  const top = () => Math.max(STEP, Math.ceil(Math.max(0, ...(week()?.days.map((d) => d.total_net) ?? [0])) / STEP) * STEP);
  const upcomingLabel = () => {
    const names = (week()?.days ?? []).filter((d) => d.status === "expected").map((d) => weekdayName(d.date));
    return names.length ? names.join(" e ") : "A receber";
  };
  const open = (id: string) => navigate(`/vendas/${encodeURIComponent(id)}`, { state: { from: "/inicio" } });
  const merchant = () => me()?.merchant;

  const pct = (part: number, total: number) => (total > 0 ? `${((part / total) * 100).toFixed(2)}%` : "0%");

  return (
    <>
      <div class="page-head">
        <div>
          <h1>
            {greeting()}
            {merchant() ? `, ${merchant()?.store_name}` : ""}
          </h1>
          <p>
            <Show when={home()} fallback={home.loading ? <Skeleton width="260px" /> : null}>
              {(h) => <>{longDate(h().today)}</>}
            </Show>
            <Show when={merchant()}>
              {(m) => (
                <>
                  {home() ? " · CNPJ " : "CNPJ "}
                  <span class="num">{maskCnpj(m().cnpj)}</span>
                </>
              )}
            </Show>
          </p>
        </div>
      </div>

      <Switch>
        <Match when={home.error}>
          <section class="block">
            <RetryState error={home.error} onRetry={() => void refetch()} what="o resumo" />
          </section>
        </Match>
        <Match when={home.loading && !home()}>
          <section class="summary" aria-busy="true" aria-label="Carregando o resumo">
            <div class="block wk">
              <Skeleton width="40%" height="36px" />
              <Skeleton height="10px" />
              <Skeleton width="70%" />
            </div>
            <div class="kpi">
              <Skeleton width="50%" />
              <Skeleton width="70%" height="24px" />
            </div>
            <div class="kpi">
              <Skeleton width="50%" />
              <Skeleton width="70%" height="24px" />
            </div>
          </section>
          <div class="cols" aria-hidden="true">
            <div class="stack">
              <section class="block">
                <div class="block-body" style={{ "padding-top": "20px" }}>
                  <Skeleton height="220px" radius="var(--radius-md)" />
                </div>
              </section>
            </div>
            <div class="stack">
              <section class="block">
                <div class="block-body" style={{ "padding-top": "20px" }}>
                  <Skeleton height="180px" radius="var(--radius-md)" />
                </div>
              </section>
            </div>
          </div>
        </Match>
        <Match when={home()}>
          {(h) => (
            <>
              <section class="summary" aria-label="Resumo">
                <div class="block wk">
                  <div class="wk-top">
                    <div>
                      <span class="lbl">Recebimentos desta semana</span>
                      <span class="big fig">{money(h().week.total_net)}</span>
                    </div>
                    <span class="note">
                      {`${rangeLabel(h().week.from, h().week.to)} · valores líquidos`}
                    </span>
                  </div>
                  <div
                    class="wk-bar"
                    role="img"
                    aria-label={
                      h().week.total_net
                        ? `Recebido ${money(h().week.received_net)}, cai hoje ${money(h().week.today_net)}, ${upcomingLabel().toLowerCase()} ${money(h().week.upcoming_net)}`
                        : "Sem recebimentos nesta semana"
                    }
                  >
                    <Show when={h().week.total_net > 0}>
                      <span class="seg-done" style={{ width: pct(h().week.received_net, h().week.total_net) }} />
                      <span class="seg-today" style={{ width: pct(h().week.today_net, h().week.total_net) }} />
                      <span class="seg-next" style={{ width: pct(h().week.upcoming_net, h().week.total_net) }} />
                    </Show>
                  </div>
                  <dl class="wk-legend">
                    <div>
                      <dt>
                        <i class="sw sw-done" />
                        Recebido
                      </dt>
                      <dd class="num">{money(h().week.received_net)}</dd>
                    </div>
                    <div>
                      <dt>
                        <i class="sw sw-today" />
                        Cai hoje
                      </dt>
                      <dd class="num">{money(h().week.today_net)}</dd>
                    </div>
                    <div>
                      <dt>
                        <i class="sw sw-next" />
                        {upcomingLabel()}
                      </dt>
                      <dd class="num">{money(h().week.upcoming_net)}</dd>
                    </div>
                  </dl>
                </div>
                <div class="kpi">
                  <div class="kpi-top">
                    <span>Vendas hoje</span>
                    <span class="kpi-ico">
                      <Icon name="card" />
                    </span>
                  </div>
                  <span class="v fig">{money(h().sales_today.gross)}</span>
                  <Show when={h().sales_today.count > 0 && h().sales_today.last_sale_at}>
                    {(last) => (
                      <span class="kpi-note">{`${plural(h().sales_today.count, "venda", "vendas")}, a última às ${timeHM(last())}`}</span>
                    )}
                  </Show>
                  <div class="kpi-foot">
                    <Show when={h().sales_today.count > 0} fallback={<span>Nenhuma venda</span>}>
                      <Show when={h().sales_today.change_vs_yesterday_bp !== null}>
                        <Delta
                          text={bpChange(h().sales_today.change_vs_yesterday_bp ?? 0)}
                          down={(h().sales_today.change_vs_yesterday_bp ?? 0) < 0}
                        />
                        <span>vs. ontem</span>
                      </Show>
                    </Show>
                  </div>
                </div>
                <div class="kpi">
                  <div class="kpi-top">
                    <span>Vendas em {monthName(h().today).toLowerCase()}</span>
                    <span class="kpi-ico">
                      <Icon name="chart" />
                    </span>
                  </div>
                  <span class="v fig">{money(h().month.gross)}</span>
                  <Show when={sparkPath(h().month.daily_gross)}>
                    {(s) => (
                      <svg class="spark" viewBox={`0 0 ${s().w} ${s().h}`} preserveAspectRatio="none" aria-hidden="true">
                        <path class="spark-area" d={s().area} />
                        <path class="spark-line" d={s().line} />
                        <circle class="spark-dot" cx={s().dot[0]} cy={s().dot[1]} r="3.5" />
                      </svg>
                    )}
                  </Show>
                  <div class="kpi-foot">
                    <Show when={h().month.count > 0} fallback={<span>Nenhuma venda</span>}>
                      <Show when={h().month.change_vs_previous_month_bp !== null}>
                        <Delta
                          text={bpChange(h().month.change_vs_previous_month_bp ?? 0)}
                          down={(h().month.change_vs_previous_month_bp ?? 0) < 0}
                        />
                      </Show>
                      <span>{`${plural(h().month.count, "venda", "vendas")} · vs. o mês passado até hoje`}</span>
                    </Show>
                  </div>
                </div>
              </section>

              <div class="cols">
                <div class="stack">
                  <section class="block" aria-labelledby="semana-titulo">
                    <div class="block-head">
                      <div>
                        <h2 id="semana-titulo">Recebimentos da semana</h2>
                        <p class="sub">Valor líquido por dia. Escolha um dia para ver as parcelas.</p>
                      </div>
                      <div class="legend" aria-hidden="true">
                        <span>
                          <i class="lg-done" />
                          Recebido
                        </span>
                        <span>
                          <i class="lg-next" />
                          Previsto
                        </span>
                      </div>
                    </div>
                    <Show
                      when={h().week.total_net > 0}
                      fallback={
                        <div class="block-empty">
                          <EmptyState
                            icon="calendar"
                            title="Nenhum recebimento nesta semana"
                            description="Quando a loja vender no cartão, cada parcela aparece aqui com a data em que será paga."
                          />
                        </div>
                      }
                    >
                      <div
                        class="chart"
                        role="group"
                        aria-label="Recebimentos por dia"
                        style={{ "grid-template-columns": `var(--axis-w, 34px) repeat(${h().week.days.length}, minmax(0, 1fr))` }}
                      >
                        <For each={h().week.days}>
                          {(d, i) => (
                            <button
                              type="button"
                              class="col"
                              classList={{ "is-done": d.status === "received" }}
                              style={{ "grid-column": String(i() + 2) }}
                              aria-pressed={selectedDay()?.date === d.date ? "true" : "false"}
                              aria-label={`${weekdayName(d.date)}, ${dateDM(d.date)}: ${money(d.total_net)}, ${DAY_STATUS[d.status].label.toLowerCase()}`}
                              onClick={() => setSelected(d.date)}
                            >
                              <span class="col-val num">
                                <span class="full">{money(d.total_net)}</span>
                                <span class="short">{moneyShort(d.total_net)}</span>
                              </span>
                              <span class="col-area">
                                <span class="col-bar" style={{ height: `${Math.max((d.total_net / top()) * 100, 2).toFixed(1)}%` }} />
                              </span>
                              <span class="col-day">
                                <b>{weekdayShort(d.date)}</b>
                                <span>{dateDM(d.date)}</span>
                                <span class="col-tag">
                                  <Show when={d.status === "today"}>
                                    <Badge tone="today">Hoje</Badge>
                                  </Show>
                                </span>
                              </span>
                            </button>
                          )}
                        </For>
                        <div class="axis" aria-hidden="true">
                          <span style={{ bottom: "0%" }}>0</span>
                          <span style={{ bottom: "40%" }}>{thousands(top() * 0.4)}</span>
                          <span style={{ bottom: "80%" }}>{thousands(top() * 0.8)}</span>
                        </div>
                        <div class="gridlines" aria-hidden="true">
                          <i class="base" style={{ bottom: "0%" }} />
                          <i style={{ bottom: "40%" }} />
                          <i style={{ bottom: "80%" }} />
                        </div>
                      </div>

                      <Show when={selectedDay()}>
                        {(d) => (
                          <div>
                            <div class="detail-head">
                              <h3>
                                <span id="dia-titulo">{`${weekdayName(d().date)}, ${dateDM(d().date)}`}</span>
                                <Badge tone={DAY_STATUS[d().status].tone}>{DAY_STATUS[d().status].label}</Badge>
                              </h3>
                              <span class="muted">{`${plural(d().installment_count, "parcela", "parcelas")} · ${money(d().total_net)}`}</span>
                            </div>
                            <Switch>
                              <Match when={days.error}>
                                <RetryState error={days.error} onRetry={() => void daysCtl.refetch()} what="as parcelas" />
                              </Match>
                              <Match when={days.loading}>
                                <div class="block-body" aria-busy="true" aria-label="Carregando as parcelas" style={{ display: "grid", gap: "10px" }}>
                                  <Skeleton width="80%" />
                                  <Skeleton width="70%" />
                                  <Skeleton width="75%" />
                                </div>
                              </Match>
                              <Match when={days()}>
                                <div class="tbl-wrap">
                                  <table class="tbl tbl-day" aria-labelledby="dia-titulo">
                                    <thead>
                                      <tr>
                                        <th scope="col">Venda</th>
                                        <th scope="col">Parcela</th>
                                        <th scope="col" class="r">
                                          Líquido
                                        </th>
                                      </tr>
                                    </thead>
                                    <tbody>
                                      <For each={dayInstallments()}>
                                        {(it) => (
                                          <tr>
                                            <td>
                                              <PayCell
                                                brand={it.brand}
                                                title={`${BRAND_NAME[it.brand]} ${METHOD_WORD[it.payment_method]}`}
                                                sub={`Venda de ${dateDM(it.sale_date)} · ${money(it.sale_gross)}`}
                                                onOpen={() => open(it.sale_id)}
                                              />
                                            </td>
                                            <td class="muted">{installmentLabel(it.number, it.installment_count)}</td>
                                            <td class="r num">{money(it.net)}</td>
                                          </tr>
                                        )}
                                      </For>
                                    </tbody>
                                  </table>
                                </div>
                              </Match>
                            </Switch>
                            <div class="block-foot foot-row">
                              <span>Valores líquidos, com a taxa já descontada.</span>
                              <A class="link" href="/agenda">
                                Ver agenda completa
                              </A>
                            </div>
                          </div>
                        )}
                      </Show>
                    </Show>
                  </section>

                  <section class="block" aria-labelledby="vendas-titulo">
                    <div class="block-head">
                      <div>
                        <h2 id="vendas-titulo">Últimas vendas</h2>
                        <p class="sub">Hoje</p>
                      </div>
                      <A class="btn btn-outline btn-sm" href="/vendas">
                        Ver todas
                      </A>
                    </div>
                    <Switch>
                      <Match when={sales.error}>
                        <RetryState error={sales.error} onRetry={() => void salesCtl.refetch()} what="as vendas" />
                      </Match>
                      <Match when={sales.loading}>
                        <div class="block-body" aria-busy="true" aria-label="Carregando as vendas" style={{ display: "grid", gap: "10px" }}>
                          <Skeleton width="85%" />
                          <Skeleton width="80%" />
                          <Skeleton width="82%" />
                        </div>
                      </Match>
                      <Match when={sales()?.data.length === 0}>
                        <div class="block-empty">
                          <EmptyState
                            icon="card"
                            title="Nenhuma venda ainda"
                            description="A primeira venda aparece aqui em poucos segundos, com o valor bruto, a taxa e o líquido."
                          />
                        </div>
                      </Match>
                      <Match when={sales()}>
                        {(p) => (
                          <div class="tbl-wrap">
                            <table class="tbl tbl-day tbl-home-sales" aria-labelledby="vendas-titulo">
                              <thead>
                                <tr>
                                  <th scope="col">Hora</th>
                                  <th scope="col">Forma de pagamento</th>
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
                                <For each={p().data}>
                                  {(s) => (
                                    <tr>
                                      <td class="num muted">{timeHM(s.sold_at)}</td>
                                      <td>
                                        <PayCell
                                          brand={s.brand}
                                          title={saleLabel(s.brand, s.payment_method, s.installment_count)}
                                          onOpen={() => open(s.id)}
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
                        )}
                      </Match>
                    </Switch>
                  </section>
                </div>

                <div class="stack">
                  <section class="block antec" aria-labelledby="antec-titulo">
                    <div class="antec-top">
                      <h2 id="antec-titulo">Disponível para antecipar</h2>
                      <Badge tone="muted">Simulado</Badge>
                    </div>
                    <div>
                      <span class="v fig">{money(h().anticipation_available.face_value)}</span>
                      <span class="sub">
                        {h().anticipation_available.installment_count > 0 && h().anticipation_available.last_due_date
                          ? `${plural(h().anticipation_available.installment_count, "parcela", "parcelas")} até ${dateDM(h().anticipation_available.last_due_date ?? "")}`
                          : "Nenhuma parcela a receber"}
                      </span>
                    </div>
                    <Show when={h().anticipation_available.installment_count > 0}>
                      <div class="kv">
                        <div>
                          <span>Custo estimado</span>
                          <b class="num">{money(h().anticipation_available.cost)}</b>
                        </div>
                        <div>
                          <span>Taxa</span>
                          <b class="num">{`${bp(h().anticipation_available.monthly_rate_bp)} ao mês`}</b>
                        </div>
                        <div>
                          <span>Você recebe hoje</span>
                          <b class="num">{money(h().anticipation_available.net)}</b>
                        </div>
                      </div>
                      <A class="btn btn-outline btn-block" href="/antecipacao">
                        Escolher parcelas
                      </A>
                    </Show>
                    <p class="note">Simulação sem dinheiro real. Nada muda no saldo até você confirmar.</p>
                  </section>

                  <section class="block" aria-labelledby="tipo-titulo">
                    <div class="block-head">
                      <div>
                        <h2 id="tipo-titulo">Por tipo de pagamento</h2>
                        <p class="sub">Recebimentos desta semana</p>
                      </div>
                    </div>
                    <Show
                      when={h().week.by_kind.length > 0}
                      fallback={
                        <div class="block-empty">
                          <EmptyState icon="chart" title="Sem dados ainda" description="A divisão por tipo de pagamento aparece depois da primeira venda." />
                        </div>
                      }
                    >
                      <div class="types">
                        <div class="types-bar" aria-hidden="true">
                          <For each={h().week.by_kind}>{(k) => <span class={KIND[k.kind].cls} style={{ width: `${k.share_bp / 100}%` }} />}</For>
                        </div>
                        <ul>
                          <For each={h().week.by_kind}>
                            {(k) => (
                              <li>
                                <i class={`sw ${KIND[k.kind].cls}`} />
                                <span>{KIND[k.kind].label}</span>
                                <span class="num">{money(k.total_net)}</span>
                                <span class="when">{`${KIND[k.kind].when} · ${bp(k.share_bp).replace(/,00%$/, "%")} da semana`}</span>
                              </li>
                            )}
                          </For>
                        </ul>
                      </div>
                    </Show>
                  </section>
                </div>
              </div>
            </>
          )}
        </Match>
      </Switch>
    </>
  );
}
