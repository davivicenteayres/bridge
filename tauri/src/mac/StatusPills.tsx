export function StatusPills({ words }: { words: string[] }) {
  if (words.length === 0) return null;
  return (
    <div className="status-pills">
      {words.map((word) => (
        <span key={word} className="pill gray">
          {word}
        </span>
      ))}
    </div>
  );
}
