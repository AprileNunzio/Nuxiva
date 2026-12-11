import React from 'react';
import {
  Radio,
  RefreshCw,
  Trash2,
  Plus,
} from 'lucide-react';
import { IptvState } from './useIptvView';

export const TunersTab: React.FC<{ readonly s: IptvState }> = ({ s }) => {
  const { t, tunersList, scanningTunerId, discoveringTuners, showAddTunerModal, setShowAddTunerModal, newTunerName, setNewTunerName, newTunerType, setNewTunerType, newTunerDevice, setNewTunerDevice, handleDiscoverTuners, handleAddTunerSubmit, handleRemoveTuner, handleScanTuner } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white/50 p-4">
        <div>
          <h3 className="text-sm font-bold text-slate-900 mb-1">{t('tuners_title')}</h3>
          <p className="text-xs text-slate-500">{t('tuners_description')}</p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={discoveringTuners}
            onClick={handleDiscoverTuners}
            className="flex items-center gap-1.5 rounded-lg border border-slate-300 bg-slate-100 px-3 py-1.5 text-xs font-semibold text-slate-800 hover:bg-slate-200 disabled:opacity-50 transition"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${discoveringTuners ? 'animate-spin text-cyan-600' : ''}`} />
            <span>{discoveringTuners ? t('discovering_tuners') : t('discover_tuners')}</span>
          </button>

          <button
            type="button"
            onClick={() => setShowAddTunerModal(true)}
            className="flex items-center gap-1.5 rounded-lg bg-cyan-600 px-3 py-1.5 text-xs font-bold text-white hover:bg-cyan-500 transition shadow-sm"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{t('add_tuner_manual')}</span>
          </button>
        </div>
      </div>

      {showAddTunerModal && (
        <div className="rounded-xl border border-cyan-500/40 bg-white/90 p-4 shadow-xl">
          <h4 className="text-xs font-bold text-slate-900 mb-3 flex items-center justify-between">
            <span>{t('add_tuner_manual')}</span>
            <button
              type="button"
              onClick={() => setShowAddTunerModal(false)}
              className="text-slate-500 hover:text-slate-900"
            >
              ×
            </button>
          </h4>
          <form onSubmit={handleAddTunerSubmit} className="flex flex-col gap-3">
            <div className="grid grid-cols-1 cq-sm:grid-cols-3 gap-3">
              <div>
                <label className="block text-[11px] font-bold text-slate-500 mb-1">{t('tuner_name')}</label>
                <input
                  type="text"
                  required
                  value={newTunerName}
                  onChange={(e) => setNewTunerName(e.target.value)}
                  placeholder="es. Ricevitore USB DVB-T2"
                  className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
                />
              </div>

              <div>
                <label className="block text-[11px] font-bold text-slate-500 mb-1">{t('tuner_type')}</label>
                <select
                  value={newTunerType}
                  onChange={(e) => setNewTunerType(e.target.value)}
                  className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
                >
                  <option value="dvb_t2">DVB-T / DVB-T2 (Digitale Terrestre)</option>
                  <option value="hdhomerun">HDHomeRun (Sintonizzatore di Rete)</option>
                  <option value="sat_ip">SAT&gt;IP (Satellite / Terrestre IP)</option>
                  <option value="enigma2">Enigma2 / Dreambox OpenWebif</option>
                </select>
              </div>

              <div>
                <label className="block text-[11px] font-bold text-slate-500 mb-1">{t('tuner_device')}</label>
                <input
                  type="text"
                  required
                  value={newTunerDevice}
                  onChange={(e) => setNewTunerDevice(e.target.value)}
                  placeholder="/dev/dvb/adapter0 oppure 192.168.1.150:65001"
                  className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
                />
              </div>
            </div>

            <div className="flex justify-end gap-2 mt-2">
              <button
                type="button"
                onClick={() => setShowAddTunerModal(false)}
                className="rounded-lg border border-slate-300 bg-slate-100 px-3 py-1.5 text-xs font-semibold text-slate-600"
              >
                Annulla
              </button>
              <button
                type="submit"
                className="rounded-lg bg-cyan-600 px-4 py-1.5 text-xs font-bold text-white hover:bg-cyan-500"
              >
                {t('save_tuner')}
              </button>
            </div>
          </form>
        </div>
      )}

      {tunersList.length === 0 ? (
        <div className="rounded-xl border border-slate-200/80 bg-white/40 p-8 text-center">
          <Radio className="mx-auto h-12 w-12 text-slate-600 mb-3" />
          <h4 className="text-sm font-bold text-slate-900 mb-1">Nessun Tuner Rilevato</h4>
          <p className="text-xs text-slate-500 max-w-md mx-auto mb-4">{t('tuners_empty')}</p>
          <div className="flex items-center justify-center gap-3">
            <button
              type="button"
              onClick={handleDiscoverTuners}
              className="rounded-lg border border-slate-300 bg-slate-100 px-4 py-2 text-xs font-semibold text-slate-900 hover:bg-slate-200 transition"
            >
              {t('discover_tuners')}
            </button>
            <button
              type="button"
              onClick={() => setShowAddTunerModal(true)}
              className="rounded-lg bg-cyan-600 px-4 py-2 text-xs font-bold text-white hover:bg-cyan-500 transition"
            >
              {t('add_tuner_manual')}
            </button>
          </div>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 cq-md:grid-cols-2 cq-lg:grid-cols-3">
          {tunersList.map((tuner) => (
            <div
              key={tuner.id}
              className="flex flex-col justify-between rounded-xl border border-slate-200 bg-white/70 p-4 shadow-sm"
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Radio className="h-5 w-5 text-emerald-600" />
                    <span className="text-xs font-bold uppercase tracking-wider text-slate-500">
                      {tuner.type.toUpperCase()}
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                        tuner.status === 'online'
                          ? 'bg-emerald-500/20 text-emerald-700'
                          : 'bg-amber-500/20 text-amber-700'
                      }`}
                    >
                      {tuner.status.toUpperCase()}
                    </span>
                    <button
                      type="button"
                      onClick={() => handleRemoveTuner(tuner.id)}
                      className="text-slate-500 hover:text-rose-600 p-1"
                      title={t('delete_tuner')}
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                <h4 className="mt-2 text-sm font-bold text-slate-900">{tuner.name}</h4>
                <p className="text-[11px] font-mono text-slate-500 mt-0.5">{tuner.device}</p>

                <div className="mt-4 flex flex-col gap-2 rounded-lg bg-slate-50/60 p-3 border border-slate-200">
                  <div>
                    <div className="flex justify-between text-[10px] font-bold text-slate-500">
                      <span>{t('signal_strength')}</span>
                      <span className="text-emerald-600">{tuner.signal_strength}%</span>
                    </div>
                    <div className="mt-1 h-1.5 w-full rounded-full bg-slate-100 overflow-hidden">
                      <div
                        className="h-full bg-emerald-500"
                        style={{ width: `${tuner.signal_strength}%` }}
                      />
                    </div>
                  </div>

                  <div>
                    <div className="flex justify-between text-[10px] font-bold text-slate-500">
                      <span>{t('signal_quality')}</span>
                      <span className="text-cyan-600">{tuner.signal_quality}%</span>
                    </div>
                    <div className="mt-1 h-1.5 w-full rounded-full bg-slate-100 overflow-hidden">
                      <div
                        className="h-full bg-cyan-500"
                        style={{ width: `${tuner.signal_quality}%` }}
                      />
                    </div>
                  </div>

                  <div className="flex justify-between pt-1 text-[11px]">
                    <span className="text-slate-500">{t('channels_locked')}</span>
                    <span className="font-bold text-slate-900">{tuner.channels_count} canali</span>
                  </div>
                </div>
              </div>

              <div className="mt-4 pt-3 border-t border-slate-200">
                <button
                  type="button"
                  disabled={scanningTunerId === tuner.id}
                  onClick={() => handleScanTuner(tuner.id)}
                  className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-xs font-semibold text-slate-800 hover:bg-slate-200 disabled:opacity-50 transition"
                >
                  <RefreshCw
                    className={`h-3.5 w-3.5 ${scanningTunerId === tuner.id ? 'animate-spin text-cyan-600' : ''}`}
                  />
                  <span>{scanningTunerId === tuner.id ? t('scanning') : t('scan_frequencies')}</span>
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
