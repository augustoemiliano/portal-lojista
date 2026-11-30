import { A, useLocation, useNavigate } from "@solidjs/router";
import { createEffect, createSignal, For, on, type JSX } from "solid-js";
import { Drawer } from "../components/Drawer";
import { Icon } from "../components/Icon";
import { LogoMark, PRODUCT_NAME } from "../components/Logo";
import { Menu, type MenuItem } from "../components/Menu";
import { showToast } from "../components/Toast";
import { MAIN_NAV, SUPPORT_NAV, type NavItem } from "./nav";

function NavLinks(props: { onNavigate?: () => void; withProductLabel?: boolean }) {
  const link = (item: NavItem) => (
    <A href={item.href} end onClick={() => props.onNavigate?.()}>
      <Icon name={item.icon} />
      {item.label}
    </A>
  );
  return (
    <nav class="nav" aria-label="Principal">
      {props.withProductLabel ? <span class="nav-label">{PRODUCT_NAME}</span> : null}
      <For each={MAIN_NAV}>{link}</For>
      <span class="nav-label">Suporte</span>
      <For each={SUPPORT_NAV}>{link}</For>
    </nav>
  );
}

/** Lojista portal frame: side menu on desktop, top bar and drawer on mobile (prototype: .shell). */
export function AppShell(props: { children?: JSX.Element }) {
  const navigate = useNavigate();
  const location = useLocation();
  const [drawerOpen, setDrawerOpen] = createSignal(false);

  // Close the drawer on any route change, including browser back and forward.
  createEffect(on(() => location.pathname, () => setDrawerOpen(false), { defer: true }));

  const userItems: MenuItem[] = [
    { label: "Minha conta", icon: "user", onSelect: () => navigate("/conta") },
    { label: "Minhas taxas", icon: "percent", onSelect: () => navigate("/taxas") },
    {
      label: "Sair",
      icon: "logout",
      onSelect: () => {
        navigate("/entrar");
        showToast("Você saiu da conta.");
      },
    },
  ];
  const menuHead = () => (
    <>
      <b>Minha conta</b>Sem sessão nesta etapa
    </>
  );

  return (
    <div class="shell">
      <aside class="side" aria-label="Menu">
        <A class="brandline" href="/inicio" aria-label={`${PRODUCT_NAME}, início`}>
          <span class="logo">
            <LogoMark />
          </span>
          <span class="pname">{PRODUCT_NAME}</span>
        </A>
        <NavLinks />
        <div class="side-foot">
          <Menu
            items={userItems}
            head={menuHead()}
            trigger={(t) => (
              <button type="button" class="user" aria-label="Minha conta" {...t}>
                <span class="avatar" aria-hidden="true">
                  <Icon name="user" />
                </span>
                <span class="two-line">
                  <b>Minha conta</b>
                  <span>Conta, taxas e sair</span>
                </span>
              </button>
            )}
          />
        </div>
      </aside>

      <div class="main">
        <header class="mtop gutter">
          <button
            type="button"
            class="icon-btn"
            aria-label="Abrir menu"
            aria-expanded={drawerOpen() ? "true" : "false"}
            onClick={() => setDrawerOpen(true)}
          >
            <Icon name="menu" />
          </button>
          <A class="logo logo-sm" href="/inicio" aria-label={`${PRODUCT_NAME}, início`}>
            <LogoMark />
          </A>
          <div class="mtop-end">
            <Menu
              items={userItems}
              head={menuHead()}
              trigger={(t) => (
                <button type="button" class="icon-btn" aria-label="Minha conta" {...t}>
                  <span class="avatar avatar-sm" aria-hidden="true">
                    <Icon name="user" />
                  </span>
                </button>
              )}
            />
          </div>
        </header>

        <main id="conteudo" class="page gutter page-in" tabindex="-1">
          {props.children}
        </main>
      </div>

      <Drawer
        open={drawerOpen()}
        onClose={() => setDrawerOpen(false)}
        label="Menu"
        head={
          <span class="logo logo-sm">
            <LogoMark />
          </span>
        }
      >
        <NavLinks withProductLabel onNavigate={() => setDrawerOpen(false)} />
      </Drawer>
    </div>
  );
}
