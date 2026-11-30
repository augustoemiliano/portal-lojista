/** Project mark: three rising bars, the last one in the accent color. */
export function LogoMark() {
  return (
    <svg class="logo-svg" viewBox="0 0 28 28" aria-hidden="true">
      <rect width="28" height="28" rx="7" style={{ fill: "var(--ink)" }} />
      <rect x="6.5" y="15" width="3.6" height="7" rx="1" style={{ fill: "var(--paper)" }} />
      <rect x="12.2" y="11" width="3.6" height="11" rx="1" style={{ fill: "var(--paper)" }} />
      <rect x="17.9" y="6" width="3.6" height="16" rx="1" style={{ fill: "var(--mark)" }} />
    </svg>
  );
}

export const PRODUCT_NAME = "Portal do Lojista";
