import type { IconName } from "../components/Icon";

export type NavItem = { href: string; label: string; icon: IconName };

/** Main menu, same order as the prototype. Rates and account live in the user menu. */
export const MAIN_NAV: NavItem[] = [
  { href: "/inicio", label: "Início", icon: "home" },
  { href: "/agenda", label: "Agenda de recebíveis", icon: "calendar" },
  { href: "/vendas", label: "Vendas", icon: "card" },
  { href: "/antecipacao", label: "Antecipação", icon: "bolt" },
  { href: "/extrato", label: "Extrato", icon: "list" },
];

export const SUPPORT_NAV: NavItem[] = [{ href: "/ajuda", label: "Ajuda", icon: "help" }];
