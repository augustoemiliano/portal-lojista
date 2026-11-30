import { For, Index, Match, Switch, type JSX } from "solid-js";
import { EmptyState } from "./EmptyState";
import { Skeleton } from "./Skeleton";

export type Column<Row> = {
  key: string;
  header: string;
  align?: "left" | "right";
  /** Renders the cell. Values arrive ready to show: the portal never computes amounts. */
  cell: (row: Row) => JSX.Element;
};

export type TableProps<Row> = {
  /** Accessible name of the table (visually hidden caption). */
  caption: string;
  columns: Column<Row>[];
  rows: Row[];
  loading?: boolean;
  /** Number of skeleton rows while loading. */
  loadingRows?: number;
  emptyTitle?: string;
  emptyDescription?: string;
};

export function Table<Row>(props: TableProps<Row>) {
  const alignClass = (c: Column<Row>) => (c.align === "right" ? "r" : undefined);

  return (
    // Focusable so keyboard users can scroll a table wider than the screen.
    <div class="tbl-wrap" tabindex="0" role="region" aria-label={props.caption}>
      <table class="tbl" aria-busy={props.loading ? "true" : undefined}>
        <caption class="sr-only">{props.caption}</caption>
        <thead>
          <tr>
            <For each={props.columns}>
              {(c) => (
                <th scope="col" class={alignClass(c)}>
                  {c.header}
                </th>
              )}
            </For>
          </tr>
        </thead>
        <Switch>
          <Match when={props.loading}>
            <tbody>
              <Index each={Array.from({ length: props.loadingRows ?? 3 })}>
                {() => (
                  <tr>
                    <For each={props.columns}>
                      {(c) => (
                        <td class={alignClass(c)}>
                          <Skeleton width="72%" height="12px" />
                        </td>
                      )}
                    </For>
                  </tr>
                )}
              </Index>
            </tbody>
          </Match>
          <Match when={props.rows.length === 0}>
            <tbody class="tbl-empty">
              <tr>
                <td colSpan={props.columns.length}>
                  <EmptyState
                    title={props.emptyTitle ?? "Nada por aqui"}
                    {...(props.emptyDescription ? { description: props.emptyDescription } : {})}
                  />
                </td>
              </tr>
            </tbody>
          </Match>
          <Match when={props.rows.length > 0}>
            <tbody>
              <For each={props.rows}>
                {(row) => (
                  <tr>
                    <For each={props.columns}>{(c) => <td class={alignClass(c)}>{c.cell(row)}</td>}</For>
                  </tr>
                )}
              </For>
            </tbody>
          </Match>
        </Switch>
      </table>
    </div>
  );
}
