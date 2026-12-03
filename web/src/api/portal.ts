import { request } from "./client";

/**
 * Merchant portal routes of docs/api/openapi.yaml (home, receivables, sales).
 * Types written by hand from the contract. Every amount is in cents and every rate in
 * basis points, already computed by the core: the portal only formats them.
 */

export type Brand = "visa" | "mastercard" | "elo" | "hipercard" | "pix";
export type PaymentMethod = "credit" | "debit" | "pix";
export type DayStatus = "received" | "today" | "expected";
export type InstallmentStatus = "expected" | "received" | "anticipated";

export type HomeSummary = {
  today: string;
  week: {
    from: string;
    to: string;
    total_net: number;
    received_net: number;
    today_net: number;
    upcoming_net: number;
    days: { date: string; status: DayStatus; total_net: number; installment_count: number }[];
    by_kind: { kind: "credit_installments" | "credit_one_shot" | "debit" | "pix" | "anticipation"; total_net: number; share_bp: number }[];
  };
  sales_today: { count: number; gross: number; last_sale_at: string | null; change_vs_yesterday_bp: number | null };
  month: { count: number; gross: number; change_vs_previous_month_bp: number | null; daily_gross: number[] };
  anticipation_available: {
    installment_count: number;
    monthly_rate_bp: number;
    face_value: number;
    cost: number;
    net: number;
    last_due_date: string | null;
  };
};

export type Installment = {
  id: string;
  sale_id: string;
  brand: Brand;
  payment_method: PaymentMethod;
  number: number;
  installment_count: number;
  due_date: string;
  status: InstallmentStatus;
  gross: number;
  fee: number;
  net: number;
  sale_date: string;
  sale_gross: number;
  anticipatable?: boolean;
  anticipation_id?: string | null;
};

export type AnticipationCredit = { anticipation_id: string; installment_count: number; face_value: number; cost: number; net: number };

export type ReceivablesWeek = {
  from: string;
  to: string;
  total_net: number;
  previous_from: string | null;
  previous_to: string | null;
  next_from: string | null;
  next_to: string | null;
  days: { date: string; status: DayStatus; total_net: number; installments: Installment[]; anticipations: AnticipationCredit[] }[];
};

export type SaleSummary = {
  id: string;
  sold_at: string;
  brand: Brand;
  payment_method: PaymentMethod;
  installment_count: number;
  gross: number;
  fee_bp: number;
  fee: number;
  net: number;
};

export type RateVersionRef = {
  id: string;
  rate_table_id: string;
  rate_table_name: string;
  effective_from: string;
  effective_to: string | null;
};

export type SaleDetail = SaleSummary & {
  /** São Paulo day of `sold_at`. */
  sale_date: string;
  is_today: boolean;
  /** Status of the receivables, not of the payment: every sale listed is approved. */
  status: "expected" | "partially_received" | "received" | "anticipated";
  product: "debit" | "credit_one_shot" | "credit_2_to_6" | "credit_7_to_12" | "pix";
  settlement: "instant" | "next_business_day" | "in_30_days" | "installment_every_30_days";
  rate_table_version: RateVersionRef;
  fee_matches_table: boolean;
  current_fee_bp: number;
  remainder_in_first_installment: boolean;
  has_ledger_entries: boolean;
  installments: {
    id: string;
    anticipation_id: string | null;
    number: number;
    due_date: string;
    status: InstallmentStatus;
    gross: number;
    fee: number;
    net: number;
  }[];
};

export type SalePage = {
  /** Today in São Paulo. */
  today: string;
  /** The resolved period (from `from`/`to` or the `period` shortcut). */
  period: { from: string; to: string };
  summary: { count: number; gross: number; net: number };
  days: { date: string; count: number; gross: number; net: number }[];
  data: SaleSummary[];
  next_cursor: string | null;
};

export type SalesPeriod = "today" | "last_7_days" | "this_month";
/** `from`/`to` go together and win over `period`. */
export type SalesQuery = {
  period?: SalesPeriod;
  from?: string;
  to?: string;
  payment_method?: PaymentMethod | undefined;
  amount?: string | undefined;
  cursor?: string | undefined;
  limit?: number;
};

const qs = (params: Record<string, string | number | undefined | null>) => {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null && v !== "") p.set(k, String(v));
  const s = p.toString();
  return s ? `?${s}` : "";
};

export const getHome = () => request<HomeSummary>("GET", "/v1/home", { authenticated: true });

/** Without a window the core answers the current week (Monday to Friday, São Paulo). */
export const listReceivables = (window: { from: string; to: string } | null, status?: InstallmentStatus) =>
  request<ReceivablesWeek>("GET", `/v1/receivables${qs({ from: window?.from, to: window?.to, status })}`, { authenticated: true });

export const listSales = (q: SalesQuery) =>
  request<SalePage>("GET", `/v1/sales${qs({ period: q.from ? undefined : q.period, from: q.from, to: q.to, payment_method: q.payment_method, amount: q.amount, cursor: q.cursor, limit: q.limit })}`, {
    authenticated: true,
  });

export const getSale = (id: string) => request<SaleDetail>("GET", `/v1/sales/${encodeURIComponent(id)}`, { authenticated: true });
