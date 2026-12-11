import React from 'react';
import { Loading } from '../shared/kit';
import {
  Volume2,
  Mic2,
  Sparkles,
  RefreshCw,
  Disc,
  Sliders,
  Save,
} from 'lucide-react';
import { MusicState } from './useMusicView';

export const SettingsTab: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, musicSettings, setMusicSettings, settingsLoading, settingsSaving, settingsFeedback, scanTriggered, handleSaveSettings, handleTriggerScan } = s;
  return (
    <div className="flex flex-col gap-6 max-w-3xl pb-10">
      <div className="flex items-center justify-between border-b border-slate-200 pb-3">
        <div>
          <h2 className="text-base font-bold text-slate-900 flex items-center gap-2">
            <Sliders className="h-5 w-5 text-cyan-600" />
            <span>{t('settings_title')}</span>
          </h2>
        </div>
        <div className="flex items-center gap-3">
          {settingsFeedback && (
            <span className="text-xs font-semibold text-emerald-600 bg-emerald-500/10 border border-emerald-500/30 px-3 py-1 rounded-lg">
              {settingsFeedback}
            </span>
          )}
          <button
            type="button"
            onClick={() => void handleSaveSettings()}
            disabled={settingsSaving}
            className="inline-flex items-center gap-2 rounded-lg bg-cyan-600 px-4 py-2 text-xs font-bold text-white hover:bg-cyan-500 disabled:opacity-50 transition shadow"
          >
            <Save className="h-4 w-4" />
            <span>{settingsSaving ? t('settings_saving') : t('settings_save_btn')}</span>
          </button>
        </div>
      </div>

      {settingsLoading ? (
        <Loading label={t('loading')} />
      ) : (
        <div className="grid grid-cols-1 cq-md:grid-cols-2 gap-5">
          <div className="rounded-xl border border-slate-200 bg-white/60 p-4 flex flex-col gap-4">
            <div className="flex items-center gap-2 text-cyan-600 font-bold text-xs uppercase tracking-wider border-b border-slate-200/80 pb-2">
              <Disc className="h-4 w-4" />
              <span>{t('settings_scanner_title')}</span>
            </div>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_SCANNER_ENABLED !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_SCANNER_ENABLED: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-cyan-500 focus:ring-cyan-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_scanner_enable')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_scanner_enable_desc')}
                </span>
              </div>
            </label>

            <div>
              <label className="block text-xs font-semibold text-slate-600 mb-1.5">
                {t('settings_scan_interval')}
              </label>
              <select
                value={musicSettings.NUXIVA_MUSIC_SCAN_MIN || '15'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_SCAN_MIN: e.target.value,
                  }))
                }
                className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
              >
                <option value="5">{t('settings_scan_5min')}</option>
                <option value="15">{t('settings_scan_15min')}</option>
                <option value="60">{t('settings_scan_1hour')}</option>
                <option value="360">{t('settings_scan_6hours')}</option>
              </select>
            </div>

            <div className="pt-2 border-t border-slate-200/60">
              <button
                type="button"
                onClick={() => void handleTriggerScan()}
                disabled={scanTriggered}
                className="w-full flex items-center justify-center gap-2 rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-xs font-semibold text-slate-800 hover:bg-slate-200 transition"
              >
                <RefreshCw className={`h-3.5 w-3.5 ${scanTriggered ? 'animate-spin text-cyan-600' : ''}`} />
                <span>{t('settings_scan_now')}</span>
              </button>
            </div>
          </div>

          <div className="rounded-xl border border-slate-200 bg-white/60 p-4 flex flex-col gap-4">
            <div className="flex items-center gap-2 text-amber-600 font-bold text-xs uppercase tracking-wider border-b border-slate-200/80 pb-2">
              <Mic2 className="h-4 w-4" />
              <span>{t('settings_recognition_title')}</span>
            </div>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_RECOGNITION !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_RECOGNITION: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-amber-500 focus:ring-amber-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_recognition_enable')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_recognition_desc')}
                </span>
              </div>
            </label>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_IDENTIFY !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_IDENTIFY: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-amber-500 focus:ring-amber-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_ambient_identify')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_ambient_identify_desc')}
                </span>
              </div>
            </label>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_VOICE !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_VOICE: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-amber-500 focus:ring-amber-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_voice_commands')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_voice_commands_desc')}
                </span>
              </div>
            </label>
          </div>

          <div className="rounded-xl border border-slate-200 bg-white/60 p-4 flex flex-col gap-4">
            <div className="flex items-center gap-2 text-purple-600 font-bold text-xs uppercase tracking-wider border-b border-slate-200/80 pb-2">
              <Sparkles className="h-4 w-4" />
              <span>{t('settings_metadata_title')}</span>
            </div>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_COVERS !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_COVERS: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-purple-500 focus:ring-purple-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_covers_online')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_covers_online_desc')}
                </span>
              </div>
            </label>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_LYRICS !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_LYRICS: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-purple-500 focus:ring-purple-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_lyrics_online')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_lyrics_online_desc')}
                </span>
              </div>
            </label>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_ORGANIZE !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_ORGANIZE: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-purple-500 focus:ring-purple-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_auto_organize')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_auto_organize_desc')}
                </span>
              </div>
            </label>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_TAGS !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_TAGS: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-purple-500 focus:ring-purple-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_write_tags')}
                </span>
                <span className="block text-[11px] text-slate-500 leading-relaxed">
                  {t('settings_write_tags_desc')}
                </span>
              </div>
            </label>
          </div>

          <div className="rounded-xl border border-slate-200 bg-white/60 p-4 flex flex-col gap-4">
            <div className="flex items-center gap-2 text-emerald-600 font-bold text-xs uppercase tracking-wider border-b border-slate-200/80 pb-2">
              <Volume2 className="h-4 w-4" />
              <span>{t('settings_playback_title')}</span>
            </div>

            <div>
              <label className="block text-xs font-semibold text-slate-600 mb-1.5">
                {t('settings_transcode')}
              </label>
              <select
                value={musicSettings.NUXIVA_MUSIC_TRANSCODE || 'auto'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_TRANSCODE: e.target.value,
                  }))
                }
                className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
              >
                <option value="auto">{t('settings_transcode_auto')}</option>
                <option value="never">{t('settings_transcode_never')}</option>
                <option value="always">{t('settings_transcode_always')}</option>
              </select>
            </div>

            <div>
              <label className="block text-xs font-semibold text-slate-600 mb-1.5">
                {t('settings_bitrate')}
              </label>
              <select
                value={musicSettings.NUXIVA_MUSIC_TRANSCODE_KBPS || '192'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_TRANSCODE_KBPS: e.target.value,
                  }))
                }
                className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
              >
                <option value="128">128 kbps</option>
                <option value="192">192 kbps</option>
                <option value="256">256 kbps</option>
                <option value="320">320 kbps</option>
              </select>
            </div>

            <div>
              <label className="block text-xs font-semibold text-slate-600 mb-1.5">
                {t('settings_crossfade')}
              </label>
              <select
                value={musicSettings.NUXIVA_MUSIC_CROSSFADE || '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_CROSSFADE: e.target.value,
                  }))
                }
                className="w-full rounded-lg border border-slate-300 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
              >
                <option value="0">{t('settings_crossfade_none')}</option>
                <option value="3">{t('settings_crossfade_3s')}</option>
                <option value="6">{t('settings_crossfade_6s')}</option>
                <option value="10">{t('settings_crossfade_10s')}</option>
              </select>
            </div>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_RADIO !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_RADIO: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-emerald-500 focus:ring-emerald-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_radio')}
                </span>
              </div>
            </label>

            <label className="flex items-start gap-3 cursor-pointer">
              <input
                type="checkbox"
                checked={musicSettings.NUXIVA_MUSIC_CAST !== '0'}
                onChange={(e) =>
                  setMusicSettings((prev) => ({
                    ...prev,
                    NUXIVA_MUSIC_CAST: e.target.checked ? '1' : '0',
                  }))
                }
                className="mt-0.5 rounded border-slate-300 bg-slate-50 text-emerald-500 focus:ring-emerald-500"
              />
              <div>
                <span className="block text-xs font-bold text-slate-900">
                  {t('settings_cast')}
                </span>
              </div>
            </label>
          </div>
        </div>
      )}
    </div>
  );
};
