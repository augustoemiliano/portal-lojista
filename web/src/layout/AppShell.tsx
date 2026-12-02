import { A, useLocation, useNavigate } from "@solidjs/router";
import { createEffect, createSignal, For, on, onMount, Show, type JSX } from "solid-js";
import { getMe, logout } from "../api/auth";
import { ApiError } from "../api/client";
import { Drawer } from "../components/Drawer";
import { Icon } from "../components/Icon";
import { LogoMark, PRODUCT_NAME } from "../components/Logo";
import { Menu, type MenuItem } from "../components/Menu";
import { showToast } from "../components/Toast";
import { Skeleton } from "../components/Skeleton";
import { me, setSession } from "../lib/session";
import { MAIN_NAV, SUPPORT_NAV, type NavItem } from "./nav";

/** Dev-only gallery works without a session. */
const OPEN_PATHS = new Set(["/componentes"]);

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

  // The session lives in an HttpOnly cookie: ask the core who is signed in. Without a
  // session the API client's 401 handler sends the user to /entrar.
  const [checking, setChecking] = createSignal(!me() && !OPEN_PATHS.has(location.pathname));
  onMount(async () => {
    if (!checking()) return;
    try {
      setSession(await getMe());
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
    } finally {
      setChecking(false);
    }
  });

  const signOut = async () => {
    try {
      await logout();
    } catch (err) {
      if (!(err instanceof ApiError)) throw err;
      if (err.status === 503) return; // the client already shows "fora do ar"
      // 401: the session is already gone, so the user is signed out anyway.
      if (err.status !== 401) {
        showToast("Não foi possível sair agora. Tente de novo.");
        return;
      }
    }
    setSession(null);
    navigate("/entrar", { replace: true });
    showToast("Você saiu da conta.");
  };

  // Close the drawer on any route change, including browser back and forward.
  createEffect(on(() => location.pathname, () => setDrawerOpen(false), { defer: true }));

  const userItems: MenuItem[] = [
    { label: "Minha conta", icon: "user", onSelect: () => navigate("/conta") },
    { label: "Minhas taxas", icon: "percent", onSelect: () => navigate("/taxas") },
    {
      label: "Sair",
      icon: "logout",
      onSelect: () => void signOut(),
    },
  ];
  const accountLabel = () => (me() ? `Conta de ${me()?.user.name}` : "Minha conta");
  const menuHead = () => (
    <>
      <b>{me()?.user.name ?? "Minha conta"}</b>
      {me()?.user.email ?? ""}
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
              <button type="button" class="user" aria-label={accountLabel()} {...t}>
                <span class="avatar" aria-hidden="true">
                  <Icon name="user" />
                </span>
                <span class="two-line">
                  <b>{me()?.user.name ?? "Minha conta"}</b>
                  <span>{me()?.merchant?.store_name ?? "Conta, taxas e sair"}</span>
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
                <button type="button" class="icon-btn" aria-label={accountLabel()} {...t}>
                  <span class="avatar avatar-sm" aria-hidden="true">
                    <Icon name="user" />
                  </span>
                </button>
              )}
            />
          </div>
        </header>

        <main id="conteudo" class="page gutter page-in" tabindex="-1">
          <Show
            when={!checking()}
            fallback={
              <div aria-busy="true" aria-label="Carregando" style={{ display: "flex", "flex-direction": "column", gap: "12px" }}>
                <Skeleton width="30%" height="28px" />
                <Skeleton width="60%" />
                <Skeleton height="160px" radius="var(--radius-lg)" />
              </div>
            }
          >
            {props.children}
          </Show>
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
