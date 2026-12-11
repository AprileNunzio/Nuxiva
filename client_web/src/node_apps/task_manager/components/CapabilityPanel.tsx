import React from 'react';
import { Brain, Camera, Mic, Network } from 'lucide-react';
import { useTaskManagerI18n } from '../scope';
import { NodeCapabilities } from '../types';

const CAPABILITIES = [
  {
    key: 'voice_studio' as const,
    titleKey: 'cap_voice_studio',
    descKey: 'cap_voice_studio_desc',
    icon: Mic,
    accent: 'from-amber-500/20 to-orange-500/20 text-amber-300 border-amber-500/30',
  },
  {
    key: 'brain_llm' as const,
    titleKey: 'cap_brain_llm',
    descKey: 'cap_brain_llm_desc',
    icon: Brain,
    accent: 'from-cyan-500/20 to-blue-500/20 text-cyan-300 border-cyan-500/30',
  },
  {
    key: 'vision_camera' as const,
    titleKey: 'cap_vision_camera',
    descKey: 'cap_vision_camera_desc',
    icon: Camera,
    accent: 'from-purple-500/20 to-pink-500/20 text-purple-300 border-purple-500/30',
  },
  {
    key: 'mesh_hub' as const,
    titleKey: 'cap_mesh_hub',
    descKey: 'cap_mesh_hub_desc',
    icon: Network,
    accent: 'from-emerald-500/20 to-teal-500/20 text-emerald-300 border-emerald-500/30',
  },
] as const;

interface CapabilityPanelProps {
  readonly capabilities: NodeCapabilities | undefined;
  readonly togglingCap: string | null;
  readonly onToggle: (capability: keyof NodeCapabilities) => void;
}

export const CapabilityPanel: React.FC<CapabilityPanelProps> = ({ capabilities, togglingCap, onToggle }) => {
  const { t } = useTaskManagerI18n();
  return (
    <div className="rounded-2xl border border-slate-800 bg-slate-900/60 p-4 sm:p-5">
      <div className="mb-3 flex flex-col sm:flex-row sm:items-center justify-between gap-2">
        <div>
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
            {t('mesh_workload_capabilities_title')}
          </h3>
          <p className="text-xs text-slate-400 mt-0.5">{t('mesh_workload_capabilities_desc')}</p>
        </div>
      </div>

      <div className="grid gap-3 cq-sm:grid-cols-2 cq-lg:grid-cols-4">
        {CAPABILITIES.map((cap) => {
          const Icon = cap.icon;
          const isEnabled = Boolean(capabilities?.[cap.key]);
          const isPending = togglingCap === cap.key;

          return (
            <div
              key={cap.key}
              className={`rounded-xl border p-3.5 flex flex-col justify-between gap-3 transition ${
                isEnabled
                  ? 'border-slate-700 bg-slate-900/90'
                  : 'border-slate-800/60 bg-slate-950/40 opacity-60'
              }`}
            >
              <div className="flex items-start justify-between gap-2">
                <div className="flex items-center gap-2">
                  <span className={`flex h-8 w-8 items-center justify-center rounded-lg border ${cap.accent}`}>
                    <Icon className="h-4 w-4" />
                  </span>
                  <div>
                    <strong className="text-xs font-semibold text-white block">{t(cap.titleKey)}</strong>
                    <span className="text-[10px] text-slate-400 block line-clamp-1">{t(cap.descKey)}</span>
                  </div>
                </div>
              </div>

              <div className="flex items-center justify-between pt-2 border-t border-slate-800/80">
                <span
                  className={`text-[10px] font-mono font-bold uppercase ${
                    isEnabled ? 'text-emerald-400' : 'text-on-surface-variant'
                  }`}
                >
                  {isEnabled ? t('cap_enabled') : t('cap_disabled')}
                </span>
                <button
                  type="button"
                  onClick={() => onToggle(cap.key)}
                  disabled={isPending}
                  className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition ${
                    isEnabled
                      ? 'border border-rose-500/40 bg-rose-500/10 text-rose-300 hover:bg-rose-500/20'
                      : 'border border-emerald-500/40 bg-emerald-500/10 text-emerald-300 hover:bg-emerald-500/20'
                  } disabled:opacity-50`}
                >
                  {isPending ? '...' : isEnabled ? t('disable_action') : t('enable_action')}
                </button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};
