const mark = /(\ue000[^\ue001]*\ue001|`[^`]*`)/;

export function Said({ line }: { line: string }) {
  let at = 0;
  return line.split(mark).map((piece) => {
    const key = at;
    at += piece.length;
    if (piece.startsWith("\ue000")) return <b key={key}>{piece.slice(1, -1)}</b>;
    return piece.startsWith("`") ? <code key={key}>{piece.slice(1, -1)}</code> : piece;
  });
}
