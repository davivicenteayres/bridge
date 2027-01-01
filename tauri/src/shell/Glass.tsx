import type { ReactNode } from "react";

export type Tint = "orange" | "red";

export function Glass({
  children,
  className,
  tint,
  label,
}: {
  children: ReactNode;
  className?: string | undefined;
  tint?: Tint | undefined;
  label?: string;
}) {
  const classes = ["glass", className, tint ? `tint-${tint}` : undefined].filter(Boolean).join(" ");
  return (
    <section className={classes} aria-label={label}>
      {children}
    </section>
  );
}

export function Page({
  title,
  lines,
  back,
  children,
}: {
  title: string;
  lines: { text: string; problem?: boolean }[];
  back?: { label: string; onClick: () => void };
  children: ReactNode;
}) {
  return (
    <div className="page">
      <header className="page-head">
        {back ? (
          <button type="button" className="link back" onClick={back.onClick}>
            ‹ {back.label}
          </button>
        ) : null}
        <h1>{title}</h1>
        {lines.map((line) => (
          <p key={line.text} className={line.problem ? "problem" : undefined}>
            {line.text}
          </p>
        ))}
      </header>
      {children}
    </div>
  );
}
