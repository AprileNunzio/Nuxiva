import { Check } from 'lucide-react';
import { STEPS, type StepId } from './types';

interface Props {
  readonly current: StepId;
  readonly label: (id: StepId) => string;
}

export function StepIndicator({ current, label }: Props) {
  const index = STEPS.indexOf(current);
  return (
    <ol className="flex flex-wrap items-center gap-x-3 gap-y-2" aria-label="steps">
      {STEPS.map((id, i) => {
        const done = i < index;
        const active = i === index;
        return (
          <li key={id} className="flex items-center gap-2" aria-current={active ? 'step' : undefined}>
            <span
              className={`flex h-6 w-6 items-center justify-center rounded-full text-[11px] font-bold ${
                done
                  ? 'bg-primary text-on-primary'
                  : active
                    ? 'border-2 border-primary text-primary'
                    : 'border border-outline-variant text-on-surface-variant'
              }`}
            >
              {done ? <Check className="h-3.5 w-3.5" /> : i + 1}
            </span>
            <span className={`text-xs ${active ? 'font-bold text-on-surface' : 'text-on-surface-variant'}`}>{label(id)}</span>
          </li>
        );
      })}
    </ol>
  );
}
