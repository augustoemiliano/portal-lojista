/**
 * Development-only mock of the merchant portal routes of docs/api/openapi.yaml:
 * GET /v1/home, /v1/receivables, /v1/sales and /v1/sales/{id}.
 *
 * It plays the core, so it is the one place outside the core that applies the contract's
 * rules: fee = round_half_up(gross × bp / 10000), net = gross − fee, even split with the
 * leftover cents on the 1st installment, and due dates (pix on the sale date, debit on the
 * next business day, credit installment n on sale date + 30 × n days moved off weekends).
 * Where the contract has an example (home, the week of 23–27 Nov, today's sales and two
 * sale details) the mock answers that example verbatim. "Today" is 2026-11-25, as in the
 * contract.
 */

type Brand = "visa" | "mastercard" | "elo" | "hipercard" | "pix";
type Method = "credit" | "debit" | "pix";
type Status = "expected" | "received" | "anticipated";

export const TODAY = "2026-11-25";

// ---------------------------------------------------------------- dates (UTC calendar math)
const toDate = (iso: string) => {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(Date.UTC(y ?? 1970, (m ?? 1) - 1, d ?? 1));
};
const toIso = (dt: Date) => dt.toISOString().slice(0, 10);
const addDays = (iso: string, n: number) => {
  const dt = toDate(iso);
  dt.setUTCDate(dt.getUTCDate() + n);
  return toIso(dt);
};
const weekday = (iso: string) => toDate(iso).getUTCDay();
const nextBusinessDay = (iso: string) => {
  let d = addDays(iso, 1);
  while (weekday(d) === 0 || weekday(d) === 6) d = addDays(d, 1);
  return d;
};
const offWeekend = (iso: string) => (weekday(iso) === 6 ? addDays(iso, 2) : weekday(iso) === 0 ? addDays(iso, 1) : iso);

/** Contract "Due dates" rule. */
export function dueDate(method: Method, saleDate: string, n: number): string {
  if (method === "pix") return saleDate;
  if (method === "debit") return nextBusinessDay(saleDate);
  return offWeekend(addDays(saleDate, 30 * n));
}

// ---------------------------------------------------------------- rates
type Row = "debit" | "credit_one_shot" | "credit_2_to_6" | "credit_7_to_12" | "pix";
const TABLES = [
  {
    ref: { id: "rtv_padrao_20260901", rate_table_id: "rt_padrao", rate_table_name: "Padrão", effective_from: "2026-09-01", effective_to: null },
    rows: { debit: [149, 169], credit_one_shot: [289, 309], credit_2_to_6: [370, 390], credit_7_to_12: [420, 440], pix: 100 },
  },
  {
    ref: { id: "rtv_padrao_20260301", rate_table_id: "rt_padrao", rate_table_name: "Padrão", effective_from: "2026-03-01", effective_to: "2026-08-31" },
    rows: { debit: [169, 189], credit_one_shot: [309, 329], credit_2_to_6: [390, 410], credit_7_to_12: [440, 460], pix: 120 },
  },
] as const;

const product = (method: Method, count: number): Row =>
  method === "pix" ? "pix" : method === "debit" ? "debit" : count <= 1 ? "credit_one_shot" : count <= 6 ? "credit_2_to_6" : "credit_7_to_12";
const settlement = (method: Method, count: number) =>
  method === "pix" ? "instant" : method === "debit" ? "next_business_day" : count <= 1 ? "in_30_days" : "installment_every_30_days";

function rateFor(brand: Brand, method: Method, count: number, saleDate: string) {
  const table = saleDate >= TABLES[0].ref.effective_from ? TABLES[0] : TABLES[1];
  const row = table.rows[product(method, count)];
  const bp = typeof row === "number" ? row : row[brand === "visa" || brand === "mastercard" ? 0 : 1];
  return { bp, table };
}
const currentBp = (brand: Brand, method: Method, count: number) => rateFor(brand, method, count, TODAY).bp;

// ---------------------------------------------------------------- sales
export type MockSale = { id: string; sold_at: string; brand: Brand; payment_method: Method; installment_count: number; gross: number };

const feeOf = (gross: number, bp: number) => Math.floor((gross * bp + 5000) / 10000); // round half up, integers only

function summary(s: MockSale) {
  const { bp } = rateFor(s.brand, s.payment_method, s.installment_count, s.sold_at.slice(0, 10));
  const fee = feeOf(s.gross, bp);
  return { ...s, fee_bp: bp, fee, net: s.gross - fee };
}

function split(total: number, n: number, k: number) {
  const part = Math.floor(total / n);
  return k === 1 ? total - part * (n - 1) : part;
}

const statusOn = (due: string): Status => (due <= TODAY ? "received" : "expected");

function installmentsOf(s: MockSale) {
  const sum = summary(s);
  const n = s.installment_count;
  const saleDate = s.sold_at.slice(0, 10);
  return Array.from({ length: n }, (_, i) => {
    const k = i + 1;
    const gross = split(s.gross, n, k);
    const net = split(sum.net, n, k);
    const due = dueDate(s.payment_method, saleDate, k);
    return { id: `ins_${s.id.slice(4)}_${k}`, number: k, due_date: due, status: statusOn(due), gross, fee: gross - net, net, anticipation_id: null };
  });
}

function detail(s: MockSale) {
  const sum = summary(s);
  const saleDate = s.sold_at.slice(0, 10);
  const { table } = rateFor(s.brand, s.payment_method, s.installment_count, saleDate);
  const installments = installmentsOf(s);
  const received = installments.filter((i) => i.status === "received").length;
  return {
    ...sum,
    sale_date: saleDate,
    is_today: saleDate === TODAY,
    status: received === 0 ? "expected" : received === installments.length ? "received" : "partially_received",
    product: product(s.payment_method, s.installment_count),
    settlement: settlement(s.payment_method, s.installment_count),
    rate_table_version: table.ref,
    fee_matches_table: true,
    current_fee_bp: currentBp(s.brand, s.payment_method, s.installment_count),
    remainder_in_first_installment: s.gross % s.installment_count !== 0 || sum.net % s.installment_count !== 0,
    has_ledger_entries: received > 0,
    installments,
  };
}

const at = (date: string, time: string) => `${date}T${time}:00-03:00`;

/** Today's sales: the contract's SalesToday example. */
const TODAY_SALES = [
  { id: "sal_20261125_1432", sold_at: at(TODAY, "14:32"), brand: "visa", payment_method: "credit", installment_count: 3, gross: 42000, fee_bp: 370, fee: 1554, net: 40446 },
  { id: "sal_20261125_1310", sold_at: at(TODAY, "13:10"), brand: "pix", payment_method: "pix", installment_count: 1, gross: 8990, fee_bp: 100, fee: 90, net: 8900 },
  { id: "sal_20261125_1147", sold_at: at(TODAY, "11:47"), brand: "mastercard", payment_method: "debit", installment_count: 1, gross: 15600, fee_bp: 149, fee: 232, net: 15368 },
  { id: "sal_20261125_1005", sold_at: at(TODAY, "10:05"), brand: "elo", payment_method: "credit", installment_count: 1, gross: 31000, fee_bp: 309, fee: 958, net: 30042 },
  { id: "sal_20261125_0921", sold_at: at(TODAY, "09:21"), brand: "visa", payment_method: "credit", installment_count: 6, gross: 86410, fee_bp: 370, fee: 3197, net: 83213 },
] as const;

/** November 1–24: generated to add up to the month totals of the Home example (212 sales, R$ 38.420,00). */
const DAILY_GROSS = [
  121000, 138000, 149000, 112000, 165000, 172000, 98000, 143000, 156000, 161000, 134000, 179000, 188000, 105000, 147000, 162000, 158000, 139000,
  191000, 204000, 148700, 153000, 170000, 164300,
];
const KINDS: [Brand, Method, number][] = [
  ["visa", "credit", 3], ["mastercard", "credit", 1], ["visa", "debit", 1], ["pix", "pix", 1], ["elo", "credit", 2],
  ["mastercard", "credit", 6], ["mastercard", "debit", 1], ["visa", "credit", 1], ["hipercard", "credit", 4], ["elo", "debit", 1],
];
function rng(seed: number) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
function monthSales(): MockSale[] {
  const out: MockSale[] = [];
  const other = 212 - TODAY_SALES.length;
  const base = DAILY_GROSS.reduce((a, b) => a + b, 0);
  let left = other;
  for (let d = 24; d >= 1; d--) {
    const r = rng(d * 7919);
    const gross = DAILY_GROSS[d - 1] ?? 0;
    const n = d === 1 ? left : Math.max(3, Math.round((gross / base) * other));
    left -= n;
    const weights: number[] = [];
    const minutes: number[] = [];
    for (let i = 0; i < n; i++) {
      weights.push(0.4 + r());
      minutes.push(Math.floor(r() * 600));
    }
    minutes.sort((a, b) => b - a);
    const tw = weights.reduce((a, b) => a + b, 0);
    let used = 0;
    const date = `2026-11-${String(d).padStart(2, "0")}`;
    for (let i = 0; i < n; i++) {
      const g = i === n - 1 ? gross - used : Math.floor((gross * (weights[i] ?? 1)) / tw);
      used += g;
      const [brand, method, count] = KINDS[Math.floor(r() * KINDS.length)] ?? KINDS[0]!;
      const hh = String(9 + Math.floor((minutes[i] ?? 0) / 60)).padStart(2, "0");
      const mm = String((minutes[i] ?? 0) % 60).padStart(2, "0");
      out.push({ id: `sal_${date.replace(/-/g, "")}_${hh}${mm}_${i}`, sold_at: at(date, `${hh}:${mm}`), brand, payment_method: method, installment_count: count, gross: g });
    }
  }
  return out;
}
const MONTH_SALES = monthSales();

/** Sales behind the installments of the two receivables weeks (ids encode the sale date and gross). */
const sale = (date: string, gross: number, brand: Brand, method: Method, count: number, time = "10:00"): MockSale => ({
  id: `sal_${date.replace(/-/g, "")}_${gross}`,
  sold_at: at(date, time),
  brand,
  payment_method: method,
  installment_count: count,
  gross,
});
const WEEK2_SALES = [
  sale("2026-10-30", 96000, "mastercard", "credit", 3, "16:20"),
  sale("2026-10-30", 60000, "visa", "credit", 1, "11:05"),
  sale("2026-08-03", 140000, "elo", "credit", 5, "15:40"),
  sale("2026-10-03", 100000, "mastercard", "credit", 2, "12:15"),
  sale("2026-09-04", 140000, "visa", "credit", 4, "17:30"),
  sale("2026-11-04", 50000, "visa", "credit", 2, "09:50"),
  sale("2026-11-04", 30000, "elo", "credit", 1, "14:10"),
];

const REGISTRY = new Map<string, MockSale>();
for (const s of [...TODAY_SALES, ...MONTH_SALES, ...WEEK2_SALES]) REGISTRY.set(s.id, s as MockSale);

// ---------------------------------------------------------------- contract examples
export const HOME = {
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
    by_kind: [
      { kind: "credit_installments", total_net: 473997, share_bp: 6215 },
      { kind: "credit_one_shot", total_net: 224799, share_bp: 2948 },
      { kind: "debit", total_net: 63868, share_bp: 837 },
    ],
  },
  sales_today: { count: 5, gross: 184000, last_sale_at: "2026-11-25T14:32:00-03:00", change_vs_yesterday_bp: 1200 },
  month: {
    count: 212,
    gross: 3842000,
    change_vs_previous_month_bp: 800,
    daily_gross: [...DAILY_GROSS, 184000],
  },
  anticipation_available: { installment_count: 15, face_value: 662310, cost: 1516, net: 660794, monthly_rate_bp: 199, last_due_date: "2026-12-04" },
};

type Ins = {
  id: string; sale_id: string; brand: Brand; payment_method: Method; number: number; installment_count: number; due_date: string;
  status: Status; gross: number; fee: number; net: number; sale_date: string; sale_gross: number; anticipatable: boolean; anticipation_id: string | null;
};
const ins = (saleId: string, brand: Brand, method: Method, number: number, count: number, due: string, status: Status, gross: number, fee: number, net: number, saleDate: string, saleGross: number): Ins => ({
  id: `ins_${saleId.slice(4)}_${number}`, sale_id: saleId, brand, payment_method: method, number, installment_count: count, due_date: due, status,
  gross, fee, net, sale_date: saleDate, sale_gross: saleGross, anticipatable: status === "expected", anticipation_id: null,
});

/** The contract's ReceivablesWeek example (23–27 Nov). */
const WEEK1: Ins[] = [
  ins("sal_20260924_128400", "visa", "credit", 2, 3, "2026-11-23", "received", 42800, 1584, 41216, "2026-09-24", 128400),
  ins("sal_20261024_59900", "mastercard", "credit", 1, 2, "2026-11-23", "received", 29950, 1108, 28842, "2026-10-24", 59900),
  ins("sal_20261120_17760", "elo", "debit", 1, 1, "2026-11-23", "received", 17760, 300, 17460, "2026-11-20", 17760),
  ins("sal_20260626_153000", "mastercard", "credit", 5, 6, "2026-11-23", "received", 25500, 995, 24505, "2026-06-26", 153000),
  ins("sal_20261123_23760", "visa", "debit", 1, 1, "2026-11-24", "received", 23760, 354, 23406, "2026-11-23", 23760),
  ins("sal_20260826_329000", "mastercard", "credit", 3, 10, "2026-11-24", "received", 32900, 1448, 31452, "2026-08-26", 329000),
  ins("sal_20261025_44280", "visa", "credit", 1, 1, "2026-11-24", "received", 44280, 1280, 43000, "2026-10-25", 44280),
  ins("sal_20260926_216600", "mastercard", "credit", 2, 4, "2026-11-25", "received", 54150, 2004, 52146, "2026-09-26", 216600),
  ins("sal_20260728_242100", "visa", "credit", 4, 6, "2026-11-25", "received", 40350, 1574, 38776, "2026-07-28", 242100),
  ins("sal_20261026_85800", "elo", "credit", 1, 3, "2026-11-25", "received", 28600, 1114, 27486, "2026-10-26", 85800),
  ins("sal_20261124_23350", "visa", "debit", 1, 1, "2026-11-25", "received", 23350, 348, 23002, "2026-11-24", 23350),
  ins("sal_20261027_99680", "visa", "credit", 1, 1, "2026-11-26", "expected", 99680, 2881, 96799, "2026-10-27", 99680),
  ins("sal_20260530_553200", "mastercard", "credit", 6, 12, "2026-11-26", "expected", 46100, 2029, 44071, "2026-05-30", 553200),
  ins("sal_20261027_52520", "mastercard", "credit", 1, 1, "2026-11-26", "expected", 52520, 1518, 51002, "2026-10-27", 52520),
  ins("sal_20260927_81000", "elo", "credit", 2, 2, "2026-11-26", "expected", 40500, 1580, 38920, "2026-09-27", 81000),
  ins("sal_20260829_126000", "visa", "credit", 3, 3, "2026-11-27", "expected", 42000, 1638, 40362, "2026-08-29", 126000),
  ins("sal_20260928_318000", "mastercard", "credit", 2, 5, "2026-11-27", "expected", 63600, 2354, 61246, "2026-09-28", 318000),
  ins("sal_20261028_35010", "visa", "credit", 1, 1, "2026-11-27", "expected", 35010, 1012, 33998, "2026-10-28", 35010),
  ins("sal_20261028_93600", "hipercard", "credit", 1, 2, "2026-11-27", "expected", 46800, 1825, 44975, "2026-10-28", 93600),
];
// Register the sales behind week 1 so their detail pages work.
const TIMES = ["09:12", "10:48", "11:30", "13:05", "14:22", "15:57", "16:41"];
WEEK1.forEach((i, k) => {
  if (!REGISTRY.has(i.sale_id)) {
    REGISTRY.set(i.sale_id, sale(i.sale_date, i.sale_gross, i.brand, i.payment_method, i.installment_count, TIMES[k % TIMES.length]));
  }
});

/** Week 2 (30 Nov–4 Dec): computed from WEEK2_SALES with the contract rules. */
function week2(): Ins[] {
  const out: Ins[] = [];
  for (const s of WEEK2_SALES) {
    for (const i of installmentsOf(s)) {
      if (i.due_date >= "2026-11-30" && i.due_date <= "2026-12-04") {
        out.push({ ...i, sale_id: s.id, brand: s.brand, payment_method: s.payment_method, installment_count: s.installment_count, sale_date: s.sold_at.slice(0, 10), sale_gross: s.gross, anticipatable: i.status === "expected", anticipation_id: null });
      }
    }
  }
  return out;
}

type Week = { from: string; to: string; previous_from: string | null; previous_to: string | null; next_from: string | null; next_to: string | null; installments: Ins[] };
const WEEKS: Record<string, Week> = {
  "2026-11-23": { from: "2026-11-23", to: "2026-11-27", previous_from: null, previous_to: null, next_from: "2026-11-30", next_to: "2026-12-04", installments: WEEK1 },
  "2026-11-30": { from: "2026-11-30", to: "2026-12-04", previous_from: "2026-11-23", previous_to: "2026-11-27", next_from: null, next_to: null, installments: week2() },
};
/** The current week (Monday to Friday, São Paulo), used when the query has no from/to. */
export const CURRENT_WEEK = { from: "2026-11-23", to: "2026-11-27" };

const dayStatus = (d: string) => (d < TODAY ? "received" : d === TODAY ? "today" : "expected");

export function receivables(from: string, to: string, status: string | null, empty: boolean) {
  const week = WEEKS[from];
  const list = empty || !week ? [] : week.installments.filter((i) => i.due_date >= from && i.due_date <= to && (!status || i.status === status));
  const dates = [...new Set(list.map((i) => i.due_date))].sort();
  const days = dates.map((date) => {
    const items = list.filter((i) => i.due_date === date);
    return { date, status: dayStatus(date), total_net: items.reduce((a, i) => a + i.net, 0), installments: items, anticipations: [] };
  });
  return {
    from,
    to,
    total_net: days.reduce((a, d) => a + d.total_net, 0),
    previous_from: week?.previous_from ?? null,
    previous_to: week?.previous_to ?? null,
    next_from: week?.next_from ?? null,
    next_to: week?.next_to ?? null,
    days,
  };
}

// ---------------------------------------------------------------- sales list
const ALL_SALES = [...TODAY_SALES.map((s) => ({ ...s })), ...MONTH_SALES.map(summary)];

export function salesPage(params: URLSearchParams, empty: boolean) {
  const period = params.get("period") ?? "today";
  const method = params.get("payment_method");
  const amount = params.get("amount");
  const limit = Math.min(100, Math.max(1, Number(params.get("limit") ?? 20) || 20));
  const offset = Number(Buffer.from(params.get("cursor") ?? "", "base64url").toString() || 0) || 0;
  // from/to (sent together, validated by the route) win over the period shortcut.
  const from = params.get("from");
  const to = params.get("to");
  const firstDay = from ?? (period === "today" ? TODAY : period === "last_7_days" ? addDays(TODAY, -6) : "2026-11-01");
  const lastDay = to ?? TODAY;
  const rows = empty
    ? []
    : ALL_SALES.filter((s) => {
        const d = s.sold_at.slice(0, 10);
        if (d < firstDay || d > lastDay) return false;
        if (method && s.payment_method !== method) return false;
        if (amount && !String(s.gross).includes(amount) && !String(s.net).includes(amount)) return false;
        return true;
      }).sort((a, b) => (a.sold_at < b.sold_at ? 1 : -1));
  const byDay = new Map<string, { date: string; count: number; gross: number; net: number }>();
  for (const s of rows) {
    const d = s.sold_at.slice(0, 10);
    const e = byDay.get(d) ?? { date: d, count: 0, gross: 0, net: 0 };
    e.count++;
    e.gross += s.gross;
    e.net += s.net;
    byDay.set(d, e);
  }
  const page = rows.slice(offset, offset + limit);
  return {
    today: TODAY,
    period: { from: firstDay, to: lastDay },
    summary: { count: rows.length, gross: rows.reduce((a, s) => a + s.gross, 0), net: rows.reduce((a, s) => a + s.net, 0) },
    days: [...byDay.values()],
    data: page,
    next_cursor: offset + limit < rows.length ? Buffer.from(String(offset + limit)).toString("base64url") : null,
  };
}

// ---------------------------------------------------------------- sale detail
/** The contract's SaleToday3x and SaleOldTable12x examples, verbatim. */
const EXAMPLES: Record<string, unknown> = {
  sal_20261125_1432: {
    ...TODAY_SALES[0],
    sale_date: "2026-11-25", is_today: true,
    status: "expected", fee_matches_table: true, product: "credit_2_to_6", settlement: "installment_every_30_days", current_fee_bp: 370,
    rate_table_version: TABLES[0].ref, remainder_in_first_installment: false, has_ledger_entries: false,
    installments: [
      { id: "ins_20261125_1432_1", number: 1, due_date: "2026-12-25", status: "expected", gross: 14000, fee: 518, net: 13482, anticipation_id: null },
      { id: "ins_20261125_1432_2", number: 2, due_date: "2027-01-25", status: "expected", gross: 14000, fee: 518, net: 13482, anticipation_id: null },
      { id: "ins_20261125_1432_3", number: 3, due_date: "2027-02-23", status: "expected", gross: 14000, fee: 518, net: 13482, anticipation_id: null },
    ],
  },
  sal_20260530_553200: {
    id: "sal_20260530_553200", sold_at: "2026-05-30T15:00:00-03:00", sale_date: "2026-05-30", is_today: false, brand: "mastercard", payment_method: "credit", installment_count: 12,
    status: "partially_received", fee_matches_table: true, product: "credit_7_to_12", settlement: "installment_every_30_days",
    gross: 553200, fee_bp: 440, fee: 24341, net: 528859, current_fee_bp: 420, rate_table_version: TABLES[1].ref,
    remainder_in_first_installment: true, has_ledger_entries: true,
    installments: [
      ["2026-06-29", "received", 2022, 44078], ["2026-07-29", "received", 2029, 44071], ["2026-08-28", "received", 2029, 44071],
      ["2026-09-28", "received", 2029, 44071], ["2026-10-27", "received", 2029, 44071], ["2026-11-26", "expected", 2029, 44071],
      ["2026-12-28", "expected", 2029, 44071], ["2027-01-25", "expected", 2029, 44071], ["2027-02-24", "expected", 2029, 44071],
      ["2027-03-26", "expected", 2029, 44071], ["2027-04-26", "expected", 2029, 44071], ["2027-05-25", "expected", 2029, 44071],
    ].map(([due, status, fee, net], i) => ({ id: `ins_20260530_553200_${i + 1}`, number: i + 1, due_date: due, status, gross: 46100, fee, net, anticipation_id: null })),
  },
};

export function saleDetail(id: string): unknown | null {
  if (EXAMPLES[id]) return EXAMPLES[id];
  const s = REGISTRY.get(id);
  return s ? detail(s) : null;
}
