import type { ReactNode } from "react";

export type Tint = "orange" | "red" | "pink";

export function Glass({
  children,
  className,
  tint,
  label,
  gone = false,
}: {
  children: ReactNode;
  className?: string | undefined;
  tint?: Tint | undefined;
  label?: string;
  gone?: boolean;
}) {
  const classes = ["glass", className, tint ? `tint-${tint}` : undefined].filter(Boolean).join(" ");
  return (
    <section
      className={classes}
      aria-label={label}
      inert={gone || undefined}
      aria-hidden={gone || undefined}
    >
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
