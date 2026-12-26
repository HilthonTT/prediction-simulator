import type { CSSProperties, ReactNode } from "react";

const BASE =
  "inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-pill text-sm font-medium whitespace-nowrap transition-colors duration-150";
export const BUTTON = `${BASE} bg-raised px-4 hover:bg-hover`;
export const PRIMARY = `${BASE} bg-accent px-5 text-white hover:bg-accent-hi`;
export const ICON = `${BASE} w-9 bg-raised text-muted hover:bg-hover hover:text-text`;
export const CARD = "rounded-card border border-border bg-surface p-5";
export const TITLE = "text-[15px] font-semibold";
export const SMALL = "text-[13px] leading-relaxed text-faint";

/** Pills where one is chosen. */
export function Tabs<T extends string | number>(props: {
  label: string;
  value: T;
  options: { value: T; name: string; title?: string }[];
  onChange: (value: T) => void;
  /** Fills the width, with an equal part for each. */
  wide?: boolean;
  /** Goes on in a second row when there is no room. */
  wrap?: boolean;
}) {
  return (
    <div
      className={`${props.wide ? "grid auto-cols-fr grid-flow-col" : "inline-flex"} ${props.wrap ? "flex-wrap" : "shrink-0"} gap-0.5 rounded-[18px] bg-raised p-1`}
      role="radiogroup"
      aria-label={props.label}
    >
      {props.options.map(({ value, name, title }) => (
        <button
          key={value}
          role="radio"
          aria-checked={value === props.value}
          title={title}
          className={`h-7 rounded-pill text-[13px] ${props.wide ? "px-1" : "px-3.5"} whitespace-nowrap text-muted transition-colors duration-150 hover:text-text aria-checked:bg-selected aria-checked:font-medium aria-checked:text-text`}
          onClick={() => props.onChange(value)}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

export function Slider(props: {
  label: string;
  hint?: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  format?: (value: number) => string;
  onChange: (value: number) => void;
}) {
  const { value, min, max } = props;
  const filled = { "--filled": `${(100 * (value - min)) / (max - min)}%` } as CSSProperties;
  return (
    <label className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1">
      <span>{props.label}</span>
      <span className="text-muted">{props.format ? props.format(value) : value}</span>
      <input
        type="range"
        className="range col-span-2 w-full rounded-pill"
        min={min}
        max={max}
        step={props.step ?? 1}
        value={value}
        style={filled}
        onChange={(event) => props.onChange(Number(event.target.value))}
      />
      {props.hint && <span className={`col-span-2 ${SMALL}`}>{props.hint}</span>}
    </label>
  );
}

export function Header(props: { title: string; about: string; children?: ReactNode }) {
  return (
    <header className="flex items-center justify-between gap-6 px-8 pt-7 pb-5">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">{props.title}</h1>
        <p className="mt-0.5 text-muted">{props.about}</p>
      </div>
      <div className="flex shrink-0 items-center gap-2.5">{props.children}</div>
    </header>
  );
}

/** The part of a screen below the header, which scrolls. */
export function Page({ children }: { children: ReactNode }) {
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pr-6 pb-8 pl-8 [scrollbar-gutter:stable] *:shrink-0">
      {children}
    </div>
  );
}

export function Loading({ text }: { text: string }) {
  return (
    <div className="flex flex-1 items-center justify-center gap-3 text-muted" role="status">
      <span className="size-5 animate-spin rounded-full border-2 border-selected border-t-accent-line" />
      {text}
    </div>
  );
}

/** How full something is, from 0 to 1. */
export function Meter({ part, color }: { part: number; color: string }) {
  return (
    <div className="h-1.5 overflow-hidden rounded-pill bg-raised">
      <div
        className="h-full rounded-pill transition-[width] duration-300"
        style={{ width: `${100 * Math.max(0, part)}%`, background: color }}
      />
    </div>
  );
}
