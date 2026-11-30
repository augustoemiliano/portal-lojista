/** Placeholder block shown while content loads. Hidden from assistive tech; the container sets aria-busy. */
export function Skeleton(props: { width?: string; height?: string; radius?: string }) {
  return (
    <span
      class="skel"
      aria-hidden="true"
      style={{
        width: props.width ?? "100%",
        height: props.height ?? "14px",
        ...(props.radius ? { "border-radius": props.radius } : {}),
      }}
    />
  );
}
