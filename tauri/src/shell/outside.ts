export function closeWhenOutside(
  page: EventTarget,
  inside: (target: EventTarget | null) => boolean,
  onClose: () => void,
): () => void {
  const pointer = (event: Event) => {
    if (!inside(event.target)) onClose();
  };
  const key = (event: Event) => {
    if ("key" in event && event.key === "Escape") onClose();
  };
  page.addEventListener("pointerdown", pointer);
  page.addEventListener("keydown", key);
  return () => {
    page.removeEventListener("pointerdown", pointer);
    page.removeEventListener("keydown", key);
  };
}
