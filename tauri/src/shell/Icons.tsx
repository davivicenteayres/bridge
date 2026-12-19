export function Controller({ className }: { className: string }) {
  return (
    <svg className={className} viewBox="0 0 24 16" aria-hidden="true">
      <path d="M6 1h12a5 5 0 0 1 5 5v1.5c0 4.5-2 7.5-4.5 7.5-1.7 0-2.6-1.4-3.6-3h-5.8c-1 1.6-1.9 3-3.6 3C3 15 1 12 1 7.5V6a5 5 0 0 1 5-5Zm1 3.5v2H5v1.5h2v2h1.5v-2h2V6.5h-2v-2H7Zm9.5 1.2a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2Zm2.5 2.6a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2Z" />
    </svg>
  );
}

export function MenuArrow() {
  return (
    <svg className="menu-arrow" viewBox="0 0 10 6" aria-hidden="true">
      <path d="M1 1l4 4 4-4" />
    </svg>
  );
}
