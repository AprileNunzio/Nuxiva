import type { ReactNode } from 'react';

const FIELD =
  'w-full rounded-xl border border-outline-variant bg-surface-container-high px-3 py-2 text-sm text-on-surface outline-none transition-colors focus:border-primary disabled:opacity-50';

export function Card({ title, hint, children }: { readonly title: string; readonly hint?: string; readonly children: ReactNode }) {
  return (
    <section className="rounded-2xl border border-outline-variant/50 bg-surface-container p-4 shadow-sm">
      <h3 className="text-sm font-bold tracking-tight text-on-surface">{title}</h3>
      {hint && <p className="mt-0.5 text-xs text-on-surface-variant">{hint}</p>}
      <div className="mt-3 flex flex-col gap-3">{children}</div>
    </section>
  );
}

interface ToggleProps {
  readonly label: string;
  readonly hint?: string;
  readonly checked: boolean;
  readonly disabled?: boolean;
  readonly onChange: (value: boolean) => void;
}

export function Toggle({ label, hint, checked, disabled = false, onChange }: ToggleProps) {
  return (
    <label className={`flex items-start justify-between gap-4 ${disabled ? 'opacity-50' : 'cursor-pointer'}`}>
      <span className="min-w-0">
        <span className="block text-sm font-medium text-on-surface">{label}</span>
        {hint && <span className="block text-xs text-on-surface-variant">{hint}</span>}
      </span>
      <span className="relative mt-0.5 inline-flex h-6 w-11 shrink-0">
        <input
          type="checkbox"
          role="switch"
          className="peer sr-only"
          checked={checked}
          disabled={disabled}
          onChange={(event) => onChange(event.target.checked)}
        />
        <span className="absolute inset-0 rounded-full bg-outline-variant transition-colors peer-checked:bg-primary peer-focus-visible:ring-2 peer-focus-visible:ring-primary" />
        <span className="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow transition-transform peer-checked:translate-x-5" />
      </span>
    </label>
  );
}

interface SelectProps<T extends string | number> {
  readonly label: string;
  readonly value: T;
  readonly options: readonly { readonly value: T; readonly label: string }[];
  readonly disabled?: boolean;
  readonly onChange: (value: T) => void;
}

export function Select<T extends string | number>({ label, value, options, disabled = false, onChange }: SelectProps<T>) {
  return (
    <label className="flex flex-col gap-1 text-xs font-medium text-on-surface-variant">
      {label}
      <select
        className={FIELD}
        value={String(value)}
        disabled={disabled}
        onChange={(event) => {
          const found = options.find((o) => String(o.value) === event.target.value);
          if (found) {
            onChange(found.value);
          }
        }}
      >
        {options.map((o) => (
          <option key={String(o.value)} value={String(o.value)}>
            {o.label}
          </option>
        ))}
      </select>
    </label>
  );
}

export function TextField({ label, value, max, onChange }: { readonly label: string; readonly value: string; readonly max: number; readonly onChange: (v: string) => void }) {
  return (
    <label className="flex flex-col gap-1 text-xs font-medium text-on-surface-variant">
      {label}
      <input className={FIELD} value={value} maxLength={max} onChange={(event) => onChange(event.target.value)} />
    </label>
  );
}

export function Choice<T extends string>({ value, options, onChange }: { readonly value: T; readonly options: readonly { readonly value: T; readonly title: string; readonly text: string }[]; readonly onChange: (v: T) => void }) {
  return (
    <div role="radiogroup" className="os-tiles [--tile-min:14rem] [--tile-gap:0.5rem]">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          onClick={() => onChange(o.value)}
          className={`rounded-xl border p-3 text-left transition-colors ${
            o.value === value ? 'border-primary bg-primary/10' : 'border-outline-variant bg-surface-container-high hover:border-primary/50'
          }`}
        >
          <span className="block text-sm font-semibold text-on-surface">{o.title}</span>
          <span className="block text-xs text-on-surface-variant">{o.text}</span>
        </button>
      ))}
    </div>
  );
}

export function Badge({ tone, children }: { readonly tone: 'ok' | 'warn' | 'off'; readonly children: ReactNode }) {
  const style = tone === 'ok' ? 'bg-emerald-500/15 text-emerald-500' : tone === 'warn' ? 'bg-amber-500/15 text-amber-500' : 'bg-outline-variant/40 text-on-surface-variant';
  return <span className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${style}`}>{children}</span>;
}
