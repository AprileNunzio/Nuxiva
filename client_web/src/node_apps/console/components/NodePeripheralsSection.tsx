import React, { useState } from 'react';
import { Bluetooth, Camera, Monitor, Printer, Radio, RefreshCw, Save, Usb, Volume2 } from 'lucide-react';

export interface PeripheralField {
  readonly key: string;
  readonly type: 'boolean' | 'number' | 'string';
  readonly label_it: string;
  readonly label_en: string;
  readonly default: unknown;
  readonly min?: number;
  readonly max?: number;
}

export interface DetectedPeripheral {
  readonly id: string;
  readonly kind: string;
  readonly name: string;
  readonly vendor: string;
  readonly device_path: string;
  readonly schema: readonly PeripheralField[];
  readonly config: Record<string, unknown>;
}

interface Props {
  readonly nodeId: string;
  readonly lang: string;
  readonly peripherals: readonly DetectedPeripheral[];
  readonly scanning: boolean;
  readonly onRescan: () => void;
  readonly onSaved: (next: readonly DetectedPeripheral[]) => void;
  readonly t: (key: string) => string;
}

function PeripheralIcon({ kind }: { readonly kind: string }) {
  const cls = 'h-7 w-7 text-cyan-300';
  if (kind === 'usb_bluetooth') return <Bluetooth className={cls} aria-hidden="true" />;
  if (kind === 'usb_zigbee') return <Radio className="h-7 w-7 text-amber-300" aria-hidden="true" />;
  if (kind === 'usb_camera') return <Camera className={cls} aria-hidden="true" />;
  if (kind === 'usb_audio') return <Volume2 className={cls} aria-hidden="true" />;
  if (kind === 'usb_printer') return <Printer className={cls} aria-hidden="true" />;
  if (kind === 'display') return <Monitor className={cls} aria-hidden="true" />;
  return <Usb className={cls} aria-hidden="true" />;
}

export const NodePeripheralsSection: React.FC<Props> = ({
  nodeId,
  lang,
  peripherals,
  scanning,
  onRescan,
  onSaved,
  t,
}) => {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<Record<string, unknown>>({});
  const [saving, setSaving] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);

  const selected = peripherals.find((p) => p.id === selectedId) ?? null;

  const openPeripheral = (item: DetectedPeripheral) => {
    setSelectedId(item.id);
    setDraft({ ...item.config });
    setFeedback(null);
  };

  const handleSave = async () => {
    if (!selected) return;
    try {
      setSaving(true);
      setFeedback(null);
      const res = await fetch(
        `/api/v5/mesh/nodes/${encodeURIComponent(nodeId)}/peripherals/${encodeURIComponent(selected.id)}/config`,
        {
          method: 'PUT',
          credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json', 'X-Nuxiva-Request': '1' },
          body: JSON.stringify({ kind: selected.kind, values: draft }),
        },
      );
      if (!res.ok) throw new Error('save_failed');
      const data = await res.json();
      if (data.scan?.peripherals) {
        onSaved(data.scan.peripherals);
      }
      setFeedback(t('peripherals_saved'));
    } catch {
      setFeedback(t('peripherals_error'));
    } finally {
      setSaving(false);
    }
  };

  return (
    <section className="node-os-apps">
      <div className="node-os-apps-head">
        <h2>{t('peripherals_label')}</h2>
        <button
          type="button"
          onClick={onRescan}
          disabled={scanning}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs font-semibold text-slate-200 hover:border-cyan-400 hover:text-white disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${scanning ? 'animate-spin' : ''}`} aria-hidden="true" />
          {t('peripherals_scan')}
        </button>
      </div>

      {peripherals.length === 0 ? (
        <p className="rounded-xl border border-slate-800 bg-slate-900/60 px-4 py-3 text-xs text-slate-300">
          {t('peripherals_empty')}
        </p>
      ) : (
        <div className="node-os-apps-grid">
          {peripherals.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => openPeripheral(item)}
              className="node-app-tile"
              style={selectedId === item.id ? { borderColor: '#22d3ee', background: 'rgba(14,116,144,0.3)' } : undefined}
            >
              <PeripheralIcon kind={item.kind} />
              <span>{item.name}</span>
              <span className="node-app-sub">{item.vendor}</span>
            </button>
          ))}
        </div>
      )}

      {selected && (
        <div className="node-peripheral-drawer">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div>
              <strong className="text-sm text-white">{selected.name}</strong>
              <p className="font-mono text-[11px] text-slate-400">{selected.device_path}</p>
            </div>
            <button
              type="button"
              onClick={() => setSelectedId(null)}
              className="rounded-md border border-slate-700 px-2.5 py-1 text-xs text-slate-300 hover:text-white"
            >
              ✕
            </button>
          </div>
          <div className="grid gap-3 cq-sm:grid-cols-2">
            {selected.schema.map((field) => {
              const label = lang === 'it' ? field.label_it : field.label_en;
              const val = draft[field.key] ?? field.default;
              if (field.type === 'boolean') {
                return (
                  <label key={field.key} className="flex items-center justify-between gap-3 rounded-lg border border-slate-800 bg-slate-950/70 px-3 py-2 text-xs text-slate-200">
                    <span>{label}</span>
                    <input
                      type="checkbox"
                      checked={Boolean(val)}
                      onChange={(e) => setDraft({ ...draft, [field.key]: e.target.checked })}
                      className="h-4 w-4 accent-cyan-400"
                    />
                  </label>
                );
              }
              return (
                <label key={field.key} className="flex flex-col gap-1 text-xs text-slate-300">
                  <span>{label}</span>
                  <input
                    type={field.type === 'number' ? 'number' : 'text'}
                    min={field.min}
                    max={field.max}
                    value={String(val ?? '')}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        [field.key]: field.type === 'number' ? Number(e.target.value) : e.target.value,
                      })
                    }
                    className="rounded-lg border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs text-white focus:border-cyan-400 focus:outline-none"
                  />
                </label>
              );
            })}
          </div>
          <div className="mt-3 flex items-center justify-between gap-3">
            <span className="text-xs text-cyan-300">{feedback || ''}</span>
            <button
              type="button"
              disabled={saving}
              onClick={handleSave}
              className="inline-flex items-center gap-1.5 rounded-lg bg-cyan-500 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-cyan-400 disabled:opacity-50"
            >
              <Save className="h-3.5 w-3.5" aria-hidden="true" />
              {t('peripherals_save')}
            </button>
          </div>
        </div>
      )}
    </section>
  );
};
