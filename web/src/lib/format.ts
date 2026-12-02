import type { Brand, DayStatus, InstallmentStatus, PaymentMethod } from "../api/portal";

/**
 * Display formatting only. Values arrive computed by the core (cents, basis points, ISO
 * dates); nothing here adds, splits or shifts them.
 */

const BRL = new Intl.NumberFormat("pt-BR", { style: "currency", currency: "BRL" });
const INT = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });

/** 128400 → "R$ 1.284,00". Integer cents are exact, so the division only places the comma. */
export const money = (cents: number) => BRL.format(cents / 100);

/** 128400 → "1.284" (whole reais, for the narrow chart labels). */
export const moneyShort = (cents: number) => INT.format(Math.trunc(cents / 100));

/** 370 → "3,70%". */
export const bp = (value: number) => `${(value / 100).toFixed(2).replace(".", ",")}%`;

/** 1200 → "+12%", -350 → "−3,5%". */
export function bpChange(value: number) {
  const pct = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 }).format(Math.abs(value) / 100);
  return `${value < 0 ? "−" : "+"}${pct}%`;
}

// Calendar dates are São Paulo days with no time: format them as UTC so no offset moves them.
const day = (iso: string) => new Date(`${iso}T00:00:00Z`);
const fmt = (opts: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat("pt-BR", { timeZone: "UTC", ...opts });
const DM = fmt({ day: "2-digit", month: "2-digit" });
const DMY = fmt({ day: "2-digit", month: "2-digit", year: "numeric" });
const DMYY = fmt({ day: "2-digit", month: "2-digit", year: "2-digit" });
const WEEKDAY = fmt({ weekday: "long" });
const WEEKDAY_SHORT = fmt({ weekday: "short" });
const DAY_MONTH = fmt({ day: "numeric", month: "long" });
const MONTH = fmt({ month: "long" });
const LONG = fmt({ weekday: "long", day: "numeric", month: "long", year: "numeric" });

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export const dateDM = (iso: string) => DM.format(day(iso));
export const dateDMY = (iso: string) => DMY.format(day(iso));
export const dateDMYY = (iso: string) => DMYY.format(day(iso));
/** "Segunda" (without "-feira"), like the prototype. */
export const weekdayName = (iso: string) => cap(WEEKDAY.format(day(iso)).replace("-feira", ""));
export const weekdayShort = (iso: string) => cap(WEEKDAY_SHORT.format(day(iso)).replace(".", ""));
export const monthName = (iso: string) => cap(MONTH.format(day(iso)));
export const longDate = (iso: string) => cap(LONG.format(day(iso)));

/** "23 a 27 de novembro", or "30 de novembro a 4 de dezembro" across months. */
export function rangeLabel(from: string, to: string) {
  const a = DAY_MONTH.format(day(from));
  const b = DAY_MONTH.format(day(to));
  return from.slice(0, 7) === to.slice(0, 7) ? `${a.split(" de ")[0]} a ${b}` : `${a} a ${b}`;
}

// Instants carry an offset; show them on the São Paulo clock.
const SP = { timeZone: "America/Sao_Paulo" } as const;
const TIME = new Intl.DateTimeFormat("pt-BR", { ...SP, hour: "2-digit", minute: "2-digit" });
const SP_DAY = new Intl.DateTimeFormat("en-CA", { ...SP, year: "numeric", month: "2-digit", day: "2-digit" });
export const timeHM = (instant: string) => TIME.format(new Date(instant));
/** The São Paulo calendar day of an instant, as YYYY-MM-DD. */
export const saoPauloDay = (instant: string) => SP_DAY.format(new Date(instant));

export const BRAND_NAME: Record<Brand, string> = { visa: "Visa", mastercard: "Mastercard", elo: "Elo", hipercard: "Hipercard", pix: "Pix" };
export const BRAND_CHIP: Record<Brand, string> = { visa: "VISA", mastercard: "MC", elo: "ELO", hipercard: "HIPER", pix: "PIX" };

/** "Crédito em 3x", "Crédito à vista", "Débito", "Pix". */
export function methodLabel(method: PaymentMethod, count: number) {
  if (method === "pix") return "Pix";
  if (method === "debit") return "Débito";
  return count > 1 ? `Crédito em ${count}x` : "Crédito à vista";
}

/** "Visa · Crédito em 3x", or just "Pix". */
export const saleLabel = (brand: Brand, method: PaymentMethod, count: number) =>
  method === "pix" ? "Pix" : `${BRAND_NAME[brand]} · ${methodLabel(method, count)}`;

/** "2 de 3" or "À vista". */
export const installmentLabel = (number: number, count: number) => (count > 1 ? `${number} de ${count}` : "À vista");

export const DAY_STATUS: Record<DayStatus, { label: string; tone: "ok" | "today" | "neutral" }> = {
  received: { label: "Recebido", tone: "ok" },
  today: { label: "Hoje", tone: "today" },
  expected: { label: "Previsto", tone: "neutral" },
};

export const INSTALLMENT_STATUS: Record<InstallmentStatus, { label: string; tone: "ok" | "neutral" | "muted" }> = {
  received: { label: "Recebido", tone: "ok" },
  expected: { label: "Previsto", tone: "neutral" },
  anticipated: { label: "Antecipado", tone: "muted" },
};

export const plural = (n: number, one: string, many: string) => `${INT.format(n)} ${n === 1 ? one : many}`;
