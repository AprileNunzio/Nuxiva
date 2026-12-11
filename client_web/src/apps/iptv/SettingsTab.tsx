import React from 'react';
import { updateSettings } from './api';
import { Calendar, RefreshCw, Shield } from 'lucide-react';
import { IptvState } from './useIptvView';

export const SettingsTab: React.FC<{ readonly s: IptvState }> = ({ s }) => {
  const { t, tvSettings, setTvSettings, epgRefreshing, epgStatusMessage, handleToggleVpnRequired, handleUpdateVpnProfile, handleRefreshEpgNow } = s;
  return (
    <div className="flex flex-col gap-4 max-w-3xl">
      <div className="rounded-xl border border-slate-200 bg-white/60 p-5 shadow-sm">
        <div className="flex items-center gap-2 mb-2">
          <Shield className="h-5 w-5 text-cyan-600" />
          <h3 className="text-sm font-bold text-slate-900">{t('vpn_security_title')}</h3>
        </div>
        <p className="text-xs text-slate-500 mb-4">{t('vpn_required_desc')}</p>

        <div className="flex flex-col gap-4 text-xs">
          <div className="flex items-center justify-between p-3 rounded-lg bg-slate-50 border border-slate-200">
            <div>
              <label className="font-semibold text-slate-800 block">{t('vpn_required_label')}</label>
              <span className="text-[11px] text-slate-500">Blocca i flussi IPTV se non protetti da VPN</span>
            </div>
            <input
              type="checkbox"
              checked={tvSettings.vpn_required}
              onChange={(e) => handleToggleVpnRequired(e.target.checked)}
              className="h-4 w-4 rounded border-slate-300 text-cyan-600 focus:ring-cyan-500"
            />
          </div>

          {tvSettings.vpn_required && (
            <div>
              <label className="block font-semibold text-slate-800 mb-1">{t('vpn_profile_label')}</label>
              <input
                type="text"
                value={tvSettings.vpn_profile}
                onChange={(e) => setTvSettings({ ...tvSettings, vpn_profile: e.target.value })}
                onBlur={(e) => handleUpdateVpnProfile(e.target.value.trim())}
                placeholder={t('vpn_profile_placeholder')}
                className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
              />
            </div>
          )}
        </div>
      </div>

      <div className="rounded-xl border border-slate-200 bg-white/60 p-5 shadow-sm">
        <div className="flex items-center gap-2 mb-2">
          <Calendar className="h-5 w-5 text-purple-600" />
          <h3 className="text-sm font-bold text-slate-900">{t('epg_xmltv_title')}</h3>
        </div>
        <p className="text-xs text-slate-500 mb-4">{t('epg_xmltv_desc')}</p>

        <div className="flex flex-col gap-3 text-xs">
          <div>
            <label className="block font-semibold text-slate-800 mb-1">{t('epg_xmltv_url')}</label>
            <input
              type="url"
              value={tvSettings.epg_url}
              onChange={(e) => setTvSettings({ ...tvSettings, epg_url: e.target.value })}
              onBlur={(e) => void updateSettings({ epg_url: e.target.value.trim() })}
              placeholder="https://epg.example/it.xml.gz"
              className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
            />
          </div>

          <div className="flex items-center gap-3 mt-1">
            <button
              type="button"
              disabled={epgRefreshing || !tvSettings.epg_url.trim()}
              onClick={handleRefreshEpgNow}
              className="flex items-center gap-1.5 rounded-lg bg-purple-600 px-4 py-2 text-xs font-bold text-white hover:bg-purple-500 disabled:opacity-50 transition"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${epgRefreshing ? 'animate-spin' : ''}`} />
              <span>{t('refresh_epg_now')}</span>
            </button>
            {epgStatusMessage && (
              <span className="text-[11px] text-purple-700">{epgStatusMessage}</span>
            )}
          </div>
        </div>
      </div>

      <div className="rounded-xl border border-slate-200 bg-white/60 p-5 shadow-sm">
        <h3 className="text-sm font-bold text-slate-900 mb-3">{t('stream_settings_title')}</h3>
        <div className="flex flex-col gap-4 text-xs">
          <div>
            <label className="block font-semibold text-slate-800 mb-1">{t('buffer_size_label')}</label>
            <p className="text-[11px] text-slate-500 mb-2">{t('buffer_size_desc')}</p>
            <select
              value={tvSettings.buffer_size}
              onChange={(e) => {
                const val = e.target.value as any;
                setTvSettings({ ...tvSettings, buffer_size: val });
                void updateSettings({ buffer_size: val });
              }}
              className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-slate-900"
            >
              <option value="low">{t('buffer_low')}</option>
              <option value="medium">{t('buffer_medium')}</option>
              <option value="high">{t('buffer_high')}</option>
            </select>
          </div>

          <div className="pt-3 border-t border-slate-200">
            <label className="block font-semibold text-slate-800 mb-1">{t('relay_signature_label')}</label>
            <p className="text-[11px] text-slate-500 mb-2">{t('relay_signature_desc')}</p>
            <span className="inline-flex items-center rounded-md bg-emerald-500/20 px-2.5 py-1 text-[11px] font-semibold text-emerald-600">
              {t('secure_relay_active')}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
};
