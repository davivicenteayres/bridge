const kept = 8;

export function nameParts(name: string): { start: string; end: string } {
  const letters = Array.from(name);
  if (letters.length <= kept * 2) return { start: name, end: "" };
  return { start: letters.slice(0, -kept).join(""), end: letters.slice(-kept).join("") };
}

export function MiddleName({ name }: { name: string }) {
  const { start, end } = nameParts(name);
  if (end === "") return <b title={name}>{name}</b>;
  return (
    <b className="middle-name" title={name}>
      <span className="hidden-text">{name}</span>
      <span className="name-start" aria-hidden="true">
        {start}
      </span>
      <span aria-hidden="true">{end}</span>
    </b>
  );
}
