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

export function AskGlass({
  children,
  className,
  tint,
  label,
}: {
  children: ReactNode;
  className?: string;
  tint?: Tint;
  label: string;
}) {
  return (
    <Glass className={["ask", className].filter(Boolean).join(" ")} tint={tint} label={label}>
      <div className="ask-body">{children}</div>
    </Glass>
  );
}

export function Page({
  title,
  lines,
  children,
}: {
  title: string;
  lines: { text: string; problem?: boolean }[];
  children: ReactNode;
}) {
  return (
    <div className="page">
      <header className="page-head">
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
