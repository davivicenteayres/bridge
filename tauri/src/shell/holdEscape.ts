function hold(event: Event): void {
  if ("key" in event && event.key === "Escape") event.preventDefault();
}

export function holdEscape(page: EventTarget): () => void {
  page.addEventListener("keydown", hold, true);
  return () => page.removeEventListener("keydown", hold, true);
}
