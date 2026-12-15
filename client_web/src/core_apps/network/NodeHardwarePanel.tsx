import React, { useEffect, useState } from 'react';
import { Cpu, Plus, Save, Sliders, Trash2 } from 'lucide-react';
import {
  NodeHardwareConfig,
  NodeHardwareResponse,
  fetchNodeHardware,
  runNodeAutocalibration,
  saveNodeHardwareConfig,
} from './api';

interface NodeHardwarePanelProps {
  readonly nodeId: string;
  readonly fallbackName: string;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

const EMBODIMENTS = ['comau_edo', 'robot_template', 'esp32_voice', 'raspberry_edge', 'tv_android', 'smart_hub', 'smartphone', 'pc_brain'];
const BOARDS = ['esp32', 'esp32_s3', 'raspberry_pi'];

export const NodeHardwarePanel: React.FC<NodeHardwarePanelProps> = ({ nodeId, fallbackName, t }) => {
  const [hw, setHw] = useState<NodeHardwareConfig | null>(null);
  const [cals, setCals] = useState<NodeHardwareResponse['calibrations']>({});
  const [busy, setBusy] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setErrorMsg(null);
    setStatusMsg(null);
    fetchNodeHardware(nodeId)
      .then((res) => {
        if (!active) return;
        setHw({ ...res.hardware, display_name: res.hardware.display_name || fallbackName });
        setCals(res.calibrations || {});
      })
      .catch(() => {
        if (!active) return;
        setHw({
          node_id: nodeId,
          display_name: fallbackName,
          aliases: [],
          room: '',
          embodiment_id: 'raspberry_edge',
          role_prompt: '',
          nearby_objects: [],
          board: 'esp32',
          links: [],
          pinout: [],
        });
      });
    return () => {
      active = false;
    };
  }, [nodeId, fallbackName]);

  if (!hw) return null;

  const handleSave = async () => {
    try {
      setBusy(true);
      setErrorMsg(null);
      setStatusMsg(null);
      const res = await saveNodeHardwareConfig(nodeId, hw);
      setHw(res.hardware);
      setCals(res.calibrations || {});
      setStatusMsg(t('hw_saved'));
    } catch (err: any) {
      setErrorMsg(err?.message || t('hw_error'));
    } finally {
      setBusy(false);
    }
  };

  const handleCalibrate = async (mode: 'hand_eye' | 'joints_homing' | 'audio_env') => {
    try {
      setBusy(true);
      setErrorMsg(null);
      setStatusMsg(null);
      const res = await runNodeAutocalibration(nodeId, mode, { embodiment_id: hw.embodiment_id });
      setCals(res.calibrations || {});
      setStatusMsg(`${t('hw_calibrated')}: ${mode}`);
    } catch (err: any) {
      setErrorMsg(err?.message || t('hw_error'));
    } finally {
      setBusy(false);
    }
  };

  const addLink = () =>
    setHw({
      ...hw,
      links: [...hw.links, { interface: 'eth0', protocol: 'rosbridge_ws', target: 'ws://192.168.12.1:9090', ip_cidr: '192.168.12.2/24', label: 'e.DO Ethernet' }],
    });

  const addPin = () =>
    setHw({
      ...hw,
      pinout: [...hw.pinout, { pin: 14, bus: 'gpio_out', role: 'relay', label: 'Pin 14' }],
    });

  return (
    <section className="network-inspector-section flex flex-col gap-3">
      <h3 className="flex items-center gap-1.5">
        <Cpu className="h-3.5 w-3.5" aria-hidden="true" />
        {t('hw_title')}
      </h3>

      {errorMsg ? <p className="network-error text-xs">{errorMsg}</p> : null}
      {statusMsg ? <p className="text-xs text-emerald-700">{statusMsg}</p> : null}

      <div className="flex flex-col gap-2 text-xs">
        <label className="flex flex-col gap-1">
          <span>{t('hw_display_name')}</span>
          <input
            className="os-input py-1 text-xs"
            value={hw.display_name}
            onChange={(e) => setHw({ ...hw, display_name: e.target.value })}
          />
        </label>

        <div className="grid grid-cols-2 gap-2">
          <label className="flex flex-col gap-1">
            <span>{t('hw_embodiment')}</span>
            <select
              className="os-input py-1 text-xs"
              value={hw.embodiment_id}
              onChange={(e) => setHw({ ...hw, embodiment_id: e.target.value })}
            >
              {EMBODIMENTS.map((id) => (
                <option key={id} value={id}>{id}</option>
              ))}
            </select>
          </label>
          <label className="flex flex-col gap-1">
            <span>{t('hw_board')}</span>
            <select
              className="os-input py-1 text-xs"
              value={hw.board}
              onChange={(e) => setHw({ ...hw, board: e.target.value })}
            >
              {BOARDS.map((b) => (
                <option key={b} value={b}>{b}</option>
              ))}
            </select>
          </label>
        </div>

        <label className="flex flex-col gap-1">
          <span>{t('hw_role_prompt')}</span>
          <textarea
            rows={2}
            className="os-input py-1 text-xs"
            placeholder={t('hw_role_placeholder')}
            value={hw.role_prompt}
            onChange={(e) => setHw({ ...hw, role_prompt: e.target.value })}
          />
        </label>

        <div className="flex items-center justify-between pt-1">
          <strong className="text-[11px] uppercase tracking-wide">{t('hw_links')}</strong>
          <button type="button" onClick={addLink} className="inline-flex items-center gap-1 text-[11px] text-cyan-700">
            <Plus className="h-3 w-3" aria-hidden="true" /> {t('hw_add')}
          </button>
        </div>
        {hw.links.map((link, idx) => (
          <div key={`${link.interface}-${idx}`} className="flex items-center gap-1 rounded border border-slate-200 p-1.5">
            <input
              className="os-input w-16 py-0.5 text-[11px]"
              value={link.interface}
              onChange={(e) => setHw({ ...hw, links: hw.links.map((l, i) => (i === idx ? { ...l, interface: e.target.value } : l)) })}
            />
            <input
              className="os-input flex-1 py-0.5 text-[11px]"
              value={link.target}
              onChange={(e) => setHw({ ...hw, links: hw.links.map((l, i) => (i === idx ? { ...l, target: e.target.value } : l)) })}
            />
            <button
              type="button"
              onClick={() => setHw({ ...hw, links: hw.links.filter((_, i) => i !== idx) })}
              className="p-1 text-rose-600"
              aria-label="remove"
            >
              <Trash2 className="h-3 w-3" aria-hidden="true" />
            </button>
          </div>
        ))}

        <div className="flex items-center justify-between pt-1">
          <strong className="text-[11px] uppercase tracking-wide">{t('hw_pinout')}</strong>
          <button type="button" onClick={addPin} className="inline-flex items-center gap-1 text-[11px] text-cyan-700">
            <Plus className="h-3 w-3" aria-hidden="true" /> {t('hw_add')}
          </button>
        </div>
        {hw.pinout.map((pin, idx) => (
          <div key={`${pin.pin}-${idx}`} className="flex items-center gap-1 rounded border border-slate-200 p-1.5">
            <input
              type="number"
              className="os-input w-14 py-0.5 text-[11px]"
              value={pin.pin}
              onChange={(e) => setHw({ ...hw, pinout: hw.pinout.map((p, i) => (i === idx ? { ...p, pin: Number(e.target.value) || 0 } : p)) })}
            />
            <input
              className="os-input w-20 py-0.5 text-[11px]"
              value={pin.bus}
              onChange={(e) => setHw({ ...hw, pinout: hw.pinout.map((p, i) => (i === idx ? { ...p, bus: e.target.value } : p)) })}
            />
            <input
              className="os-input flex-1 py-0.5 text-[11px]"
              value={pin.label}
              onChange={(e) => setHw({ ...hw, pinout: hw.pinout.map((p, i) => (i === idx ? { ...p, label: e.target.value } : p)) })}
            />
            <button
              type="button"
              onClick={() => setHw({ ...hw, pinout: hw.pinout.filter((_, i) => i !== idx) })}
              className="p-1 text-rose-600"
              aria-label="remove"
            >
              <Trash2 className="h-3 w-3" aria-hidden="true" />
            </button>
          </div>
        ))}

        <button type="button" disabled={busy} onClick={handleSave} className="network-btn network-btn-primary network-btn-block mt-1 inline-flex items-center justify-center gap-1.5">
          <Save className="h-3.5 w-3.5" aria-hidden="true" />
          {t('hw_save')}
        </button>

        <div className="pt-2">
          <strong className="mb-1.5 flex items-center gap-1 text-[11px] uppercase tracking-wide">
            <Sliders className="h-3 w-3" aria-hidden="true" />
            {t('hw_autocalibration')}
          </strong>
          <div className="grid grid-cols-3 gap-1.5">
            {(['hand_eye', 'joints_homing', 'audio_env'] as const).map((mode) => (
              <button
                key={mode}
                type="button"
                disabled={busy}
                onClick={() => handleCalibrate(mode)}
                className="network-btn network-btn-soft px-2 py-1 text-[11px]"
              >
                {t(`hw_cal_${mode}`)}
                {cals[mode]?.passed ? ' ✓' : ''}
              </button>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
};
