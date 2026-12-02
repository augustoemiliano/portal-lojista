import { Route, Router } from "@solidjs/router";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import type { Component } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { HomeSummary, ReceivablesWeek, SaleDetail as Sale, SalePage } from "../api/portal";
import { bp, dateDM, money as brl, rangeLabel, saoPauloDay, timeHM, weekdayName } from "../lib/format";
import { setSession } from "../lib/session";
import { json, ME, problem } from "../test/fetch";
import { Home } from "./Home";
import { Receivables } from "./Receivables";
import { SaleDetail } from "./SaleDetail";
import { Sales } from "./Sales";

/** Money as it appears in the DOM text (testing-library turns the no-break space into a space). */
const money = (cents: number) => brl(cents).replace(/ /g, " ");

/** Routes each fetch by path, so screens that load in parallel get the right answer. */
function api(routes: Record<string, (url: URL) => Response>) {
  const calls: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: string) => {
      const url = new URL(input, "http://test");
      calls.push(`${url.pathname}${url.search}`);
      const key = Object.keys(routes).find((k) => url.pathname === k || (k.endsWith("*") && url.pathname.startsWith(k.slice(0, -1))));
      if (!key) throw new TypeError(`no route for ${url.pathname}`);
      return routes[key]!(url);
    }),
  );
  return calls;
}

const mount = (page: Component, path: string, pattern = "*") => {
  window.history.replaceState(null, "", path);
  return render(() => (
    <Router>
      <Route path={pattern} component={page} />
    </Router>
  ));
};

const WEEK: ReceivablesWeek = {
  from: "2026-11-23",
  to: "2026-11-27",
  total_net: 112023 + 230792,
  previous_from: null,
  previous_to: null,
  next_from: "2026-11-30",
  next_to: "2026-12-04",
  days: [
    {
      date: "2026-11-23",
      status: "received",
      total_net: 112023,
      anticipations: [],
      installments: [
        { id: "ins_a_2", sale_id: "sal_20260924_128400", brand: "visa", payment_method: "credit", number: 2, installment_count: 3, due_date: "2026-11-23", status: "received", gross: 42800, fee: 1584, net: 41216, sale_date: "2026-09-24", sale_gross: 128400 },
      ],
    },
    {
      date: "2026-11-26",
      status: "expected",
      total_net: 230792,
      anticipations: [],
      installments: [
        { id: "ins_b_6", sale_id: "sal_20260530_553200", brand: "mastercard", payment_method: "credit", number: 6, installment_count: 12, due_date: "2026-11-26", status: "expected", gross: 46100, fee: 2029, net: 44071, sale_date: "2026-05-30", sale_gross: 553200 },
      ],
    },
  ],
};

const HOME: HomeSummary = {
  today: "2026-11-25",
  week: {
    from: "2026-11-23",
    to: "2026-11-27",
    total_net: 762664,
    received_net: 209881,
    today_net: 141410,
    upcoming_net: 411373,
    days: [
      { date: "2026-11-23", status: "received", total_net: 112023, installment_count: 4 },
      { date: "2026-11-24", status: "received", total_net: 97858, installment_count: 3 },
      { date: "2026-11-25", status: "today", total_net: 141410, installment_count: 4 },
      { date: "2026-11-26", status: "expected", total_net: 230792, installment_count: 4 },
      { date: "2026-11-27", status: "expected", total_net: 180581, installment_count: 4 },
    ],
    by_kind: [{ kind: "credit_installments", total_net: 473997, share_bp: 6215 }],
  },
  sales_today: { count: 5, gross: 184000, last_sale_at: "2026-11-25T14:32:00-03:00", change_vs_yesterday_bp: 1200 },
  month: { count: 212, gross: 3842000, change_vs_previous_month_bp: 800, daily_gross: [121000, 138000, 184000] },
  anticipation_available: { installment_count: 15, face_value: 662310, cost: 1516, net: 660794, monthly_rate_bp: 199, last_due_date: "2026-12-04" },
};

const SALES: SalePage = {
  today: "2026-11-25",
  period: { from: "2026-11-25", to: "2026-11-25" },
  summary: { count: 2, gross: 50990, net: 49346 },
  days: [{ date: "2026-11-25", count: 2, gross: 50990, net: 49346 }],
  data: [
    { id: "sal_20261125_1432", sold_at: "2026-11-25T14:32:00-03:00", brand: "visa", payment_method: "credit", installment_count: 3, gross: 42000, fee_bp: 370, fee: 1554, net: 40446 },
    { id: "sal_20261125_1310", sold_at: "2026-11-25T13:10:00-03:00", brand: "pix", payment_method: "pix", installment_count: 1, gross: 8990, fee_bp: 100, fee: 90, net: 8900 },
  ],
  next_cursor: null,
};

const SALE: Sale = {
  id: "sal_20260530_553200",
  sold_at: "2026-05-30T15:00:00-03:00",
  sale_date: "2026-05-30",
  is_today: false,
  brand: "mastercard",
  payment_method: "credit",
  installment_count: 2,
  status: "partially_received",
  fee_matches_table: true,
  product: "credit_7_to_12",
  settlement: "installment_every_30_days",
  gross: 92200,
  fee_bp: 440,
  fee: 4057,
  net: 88143,
  current_fee_bp: 420,
  rate_table_version: { id: "rtv_old", rate_table_id: "rt_padrao", rate_table_name: "Padrão", effective_from: "2026-03-01", effective_to: "2026-08-31" },
  remainder_in_first_installment: true,
  has_ledger_entries: true,
  installments: [
    { id: "i1", number: 1, due_date: "2026-06-29", status: "received", gross: 46100, fee: 2028, net: 44072, anticipation_id: null },
    { id: "i2", number: 2, due_date: "2026-07-29", status: "expected", gross: 46100, fee: 2029, net: 44071, anticipation_id: null },
  ],
};

beforeEach(() => setSession(ME as never));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  setSession(null);
});

describe("format", () => {
  it("shows cents, basis points and dates without changing them", () => {
    expect(brl(128400)).toBe("R$ 1.284,00");
    expect(bp(370)).toBe("3,70%");
    expect(dateDM("2027-01-25")).toBe("25/01");
    expect(weekdayName("2026-11-23")).toBe("Segunda");
    expect(rangeLabel("2026-11-23", "2026-11-27")).toBe("23 a 27 de novembro");
    expect(rangeLabel("2026-11-30", "2026-12-04")).toBe("30 de novembro a 4 de dezembro");
    expect(timeHM("2026-11-25T14:32:00-03:00")).toBe("14:32");
    expect(saoPauloDay("2026-11-26T01:30:00Z")).toBe("2026-11-25");
  });
});

describe("Home", () => {
  it("shows the core's totals and the selected day's installments", async () => {
    api({ "/v1/home": () => json(200, HOME), "/v1/receivables": () => json(200, WEEK), "/v1/sales": () => json(200, SALES) });
    mount(Home, "/inicio");
    expect(await screen.findByText(money(762664))).toBeTruthy();
    expect(screen.getByText(money(209881))).toBeTruthy();
    expect(screen.getByText("Quinta e Sexta")).toBeTruthy();
    // Today (Wednesday) is selected first; choosing Thursday shows its installments.
    fireEvent.click(screen.getByRole("button", { name: /Quinta, 26\/11/ }));
    expect(screen.getByRole("button", { name: /Quinta, 26\/11/ }).getAttribute("aria-pressed")).toBe("true");
    expect(await screen.findByText("6 de 12")).toBeTruthy();
    expect(await screen.findByText(`${money(1554)} (3,70%)`)).toBeTruthy();
  });

  it("offers to try again when the summary fails", async () => {
    let calls = 0;
    api({
      "/v1/home": () => (calls++ === 0 ? problem(500, { type: "x", title: "Algo deu errado" }) : json(200, HOME)),
      "/v1/receivables": () => json(200, WEEK),
      "/v1/sales": () => json(200, SALES),
    });
    mount(Home, "/inicio");
    fireEvent.click(await screen.findByRole("button", { name: "Tentar de novo" }));
    expect(await screen.findByText(money(762664))).toBeTruthy();
  });
});

describe("Receivables", () => {
  it("starts compact, one line per day, and opens a day on demand", async () => {
    api({ "/v1/home": () => json(200, HOME), "/v1/receivables": () => json(200, WEEK) });
    mount(Receivables, "/agenda");
    const monday = await screen.findByRole("button", { name: /Segunda.*23\/11/ });
    expect(monday.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("2 de 3")).toBeNull();
    fireEvent.click(monday);
    expect(monday.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("2 de 3")).toBeTruthy();
    expect(screen.getByText(money(41216))).toBeTruthy();
  });

  it("starts on the current week without dates, then uses the windows the core gives", async () => {
    const calls = api({ "/v1/receivables": () => json(200, WEEK) });
    mount(Receivables, "/agenda");
    await screen.findByRole("button", { name: /Segunda.*23\/11/ });
    expect(calls[0]).toBe("/v1/receivables");
    fireEvent.click(screen.getByRole("radio", { name: "Previsto" }));
    await waitFor(() => expect(calls).toContain("/v1/receivables?status=expected"));
    expect((screen.getByRole("button", { name: /Semana anterior/ }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: /Próxima semana/ }));
    // next_from / next_to straight from the response: the portal does no date math.
    await waitFor(() => expect(calls.some((c) => c.startsWith("/v1/receivables?from=2026-11-30&to=2026-12-04"))).toBe(true));
  });

  it("shows the empty state for a week without receivables", async () => {
    api({ "/v1/home": () => json(200, HOME), "/v1/receivables": () => json(200, { ...WEEK, total_net: 0, days: [] }) });
    mount(Receivables, "/agenda");
    expect(await screen.findByText("Nenhum recebimento nesta semana")).toBeTruthy();
  });
});

describe("Sales", () => {
  it("lists today's sales with the fee the core charged", async () => {
    api({ "/v1/sales": () => json(200, SALES) });
    mount(Sales, "/vendas");
    expect(await screen.findByText("Visa · Crédito em 3x")).toBeTruthy();
    expect(screen.getByText(`${money(1554)} (3,70%)`)).toBeTruthy();
    expect(screen.getByText(/2 vendas/)).toBeTruthy();
  });

  it("sends the payment method and the digits of the amount", async () => {
    const calls = api({ "/v1/sales": () => json(200, SALES) });
    mount(Sales, "/vendas");
    await screen.findByText("Visa · Crédito em 3x");
    fireEvent.click(screen.getByRole("radio", { name: "Pix" }));
    await waitFor(() => expect(calls.some((c) => c.includes("payment_method=pix"))).toBe(true));
    fireEvent.input(screen.getByLabelText("Buscar por valor"), { target: { value: "420,00" } });
    await waitFor(() => expect(calls.some((c) => c.includes("amount=42000"))).toBe(true), { timeout: 2000 });
  });

  it("names the month tab and the month summary from the core's dates", async () => {
    api({ "/v1/sales": (u) => json(200, u.searchParams.get("period") === "this_month" ? { ...SALES, period: { from: "2026-11-01", to: "2026-11-25" } } : SALES) });
    mount(Sales, "/vendas");
    await screen.findByText("Visa · Crédito em 3x");
    fireEvent.click(screen.getByRole("radio", { name: "Novembro" }));
    expect(await screen.findByText(/^Novembro, até hoje · 2 vendas/)).toBeTruthy();
  });

  it("groups other periods by day, closed until opened, and loads only the opened day", async () => {
    const calls = api({ "/v1/sales": () => json(200, SALES) });
    mount(Sales, "/vendas");
    await screen.findByText("Visa · Crédito em 3x");
    fireEvent.click(screen.getByRole("radio", { name: "7 dias" }));
    // The day that is today (per the core) is called "Hoje".
    const day = await screen.findByRole("button", { name: /Hoje.*25\/11/ });
    // The summary line follows the chosen period.
    expect(await screen.findByText(/^Últimos 7 dias · 2 vendas/)).toBeTruthy();
    expect(day.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(day);
    await waitFor(() => expect(calls).toContain("/v1/sales?from=2026-11-25&to=2026-11-25&limit=50"));
    expect(await within(document.getElementById("vdp-2026-11-25")!).findByText("Pix")).toBeTruthy();
  });
});

describe("SaleDetail", () => {
  it("shows the sale exactly as the core sent it", async () => {
    api({ "/v1/sales/*": () => json(200, SALE) });
    mount(SaleDetail, "/vendas/sal_20260530_553200", "/vendas/:id");
    expect(await screen.findByText(money(92200))).toBeTruthy();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Venda de 30/05, 15:00");
    expect(screen.getByText("Aprovada")).toBeTruthy();
    expect(screen.getByText("Parte recebida")).toBeTruthy();
    expect(screen.getByText(money(4057))).toBeTruthy();
    expect(screen.getByText("4,40% do valor bruto")).toBeTruthy();
    expect(screen.getByText(/Tabela Padrão, de 01\/03\/2026 a 31\/08\/2026: 4,40%/)).toBeTruthy();
    expect(screen.getByText(/Hoje a sua tabela cobra 4,20%/)).toBeTruthy();
    expect(screen.getByText("1 de 2 recebidas")).toBeTruthy();
    expect(screen.getByText("29/07/26")).toBeTruthy();
    expect(screen.getByText(money(44072))).toBeTruthy();
    expect(screen.getByText("A divisão não é exata: a diferença de centavos fica na 1ª parcela.")).toBeTruthy();
  });

  it("says 'Venda de hoje' when the core flags is_today", async () => {
    api({ "/v1/sales/*": () => json(200, { ...SALE, sold_at: "2026-11-25T14:32:00-03:00", sale_date: "2026-11-25", is_today: true }) });
    mount(SaleDetail, "/vendas/sal_x", "/vendas/:id");
    expect((await screen.findByRole("heading", { level: 1 })).textContent).toBe("Venda de hoje, 14:32");
  });

  it("says when the sale does not exist", async () => {
    api({ "/v1/sales/*": () => problem(404, { type: "x", title: "Não encontrado" }) });
    mount(SaleDetail, "/vendas/sal_x", "/vendas/:id");
    expect(await screen.findByText("Venda não encontrada")).toBeTruthy();
  });
});
