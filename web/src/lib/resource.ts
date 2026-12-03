import type { Resource } from "solid-js";

export type Readable<T> = (() => T | undefined) & { readonly loading: boolean; readonly error: unknown };

/**
 * Reading a Solid resource that failed throws its error, which would skip the screen's own
 * error state and reach the app's error boundary. This accessor returns `undefined` instead
 * and keeps `loading` / `error` (live, reactive getters) for the screen to decide what to show.
 */
export function readable<T>(r: Resource<T>): Readable<T> {
  const read = () => (r.error ? undefined : r());
  // defineProperties, not Object.assign: assign would copy the getters' values once.
  return Object.defineProperties(read, {
    loading: { get: () => r.loading },
    error: { get: (): unknown => r.error },
  }) as Readable<T>;
}
