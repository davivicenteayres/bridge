export function Face({ name }: { name: string }) {
  const [first] = name.trim();
  return first === undefined ? (
    <span className="face nobody" aria-hidden="true">
      <svg viewBox="0 0 16 16" fill="currentColor">
        <circle cx="8" cy="5" r="3" />
        <path d="M2.4 14.2a5.6 5.6 0 0 1 11.2 0Z" />
      </svg>
    </span>
  ) : (
    <span className="face" aria-hidden="true">
      {first.toUpperCase()}
    </span>
  );
}
