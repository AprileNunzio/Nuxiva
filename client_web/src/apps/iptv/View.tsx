import React from 'react';
import { OSAppLayout, OSSidebar, OSInspector } from '../shared/kit';
import { ChannelLogo } from './ChannelLogo';
import {
  Tv,
  Star,
  Search,
  Play,
  Square,
  RefreshCw,
  UploadCloud,
  Cast,
} from 'lucide-react';
import { CastModal } from './CastModal';
import { useIptvView } from './useIptvView';
import { EpgTab } from './EpgTab';
import { LiveTab } from './LiveTab';
import { PlaylistsTab } from './PlaylistsTab';
import { SettingsTab } from './SettingsTab';
import { TunersTab } from './TunersTab';

export const View: React.FC = () => {
  const s = useIptvView();
  const { t, activeTab, setActiveTab, query, setQuery, selectedGroup, setSelectedGroup, onlyFavorites, setOnlyFavorites, selectedTarget, setSelectedTarget, selectedChannel, setSelectedChannel, channelEpg, activeStreamChannel, isCastOpen, setIsCastOpen, uploadStatus, uploadProgress, openPicker, fileInput, handleToggleFavorite, handlePlayInApp, handleStopAll, targetList, groupsList, sidebarNavItems } = s;
  return (
    <div className="relative h-full w-full select-none overflow-hidden bg-slate-50 text-slate-900">
      {fileInput}
      {uploadStatus && (
        <div className="absolute top-4 right-4 z-40 flex items-center gap-3 rounded-xl border border-cyan-500/40 bg-white/90 backdrop-blur-md px-4 py-2.5 shadow-xl">
          <RefreshCw className="h-4 w-4 text-cyan-600 animate-spin" />
          <div className="text-xs">
            <p className="font-semibold text-slate-900">{uploadStatus}</p>
            {uploadProgress !== null && (
              <div className="mt-1 h-1 w-32 rounded-full bg-slate-100 overflow-hidden">
                <div
                  className="h-full bg-cyan-400 transition-all duration-300"
                  style={{ width: `${uploadProgress}%` }}
                />
              </div>
            )}
          </div>
        </div>
      )}

      <OSAppLayout
        sidebar={
          <OSSidebar
            title={t('title')}
            items={sidebarNavItems}
            activeId={activeTab}
            onSelect={(id) => setActiveTab(id as any)}
            footer={
              <div className="flex flex-col gap-2 pt-2 border-t border-slate-200">
                <span className="block text-[10px] font-bold uppercase tracking-wider text-slate-500">
                  {t('playback_target')}
                </span>
                <select
                  value={selectedTarget}
                  onChange={(e) => setSelectedTarget(e.target.value)}
                  className="w-full rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800 focus:border-cyan-500 focus:outline-none"
                >
                  <option value="display">{t('this_display')}</option>
                  {targetList.map((tgt) => (
                    <option key={tgt.id} value={tgt.id}>
                      {tgt.name} ({tgt.kind})
                    </option>
                  ))}
                </select>

                <button
                  type="button"
                  onClick={openPicker}
                  className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-600 hover:text-slate-900 transition"
                >
                  <UploadCloud className="h-3.5 w-3.5 text-cyan-600" />
                  <span>{t('load_m3u_file')}</span>
                </button>

                {activeStreamChannel && (
                  <button
                    type="button"
                    onClick={handleStopAll}
                    className="mt-1 flex w-full items-center justify-center gap-1.5 rounded-lg bg-rose-500/20 border border-rose-500/30 px-3 py-1.5 text-xs font-semibold text-rose-700 hover:bg-rose-500/30 transition"
                  >
                    <Square className="h-3.5 w-3.5 fill-rose-400" />
                    <span>{t('stop_stream')}</span>
                  </button>
                )}
              </div>
            }
          />
        }
        content={
          <div className="flex h-full flex-col overflow-hidden">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 bg-slate-50/60 p-3 backdrop-blur-sm">
              <div className="flex items-center gap-2 flex-1 max-w-md">
                <div className="relative w-full">
                  <Search className="absolute left-3 top-2.5 h-4 w-4 text-slate-500" />
                  <input
                    type="text"
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    placeholder={t('search_channels')}
                    className="w-full rounded-xl border border-slate-200 bg-white/80 pl-9 pr-3 py-1.5 text-xs text-slate-900 placeholder-slate-500 focus:border-cyan-500 focus:outline-none"
                  />
                  {query && (
                    <button
                      type="button"
                      onClick={() => setQuery('')}
                      className="absolute right-3 top-2.5 text-slate-500 hover:text-slate-900"
                    >
                      ×
                    </button>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-2">
                {groupsList.length > 0 && (
                  <select
                    value={selectedGroup}
                    onChange={(e) => setSelectedGroup(e.target.value)}
                    className="rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-800 focus:border-cyan-500 focus:outline-none"
                  >
                    <option value="">{t('all_categories')}</option>
                    {groupsList.map((g) => (
                      <option key={g} value={g}>
                        {g}
                      </option>
                    ))}
                  </select>
                )}

                <button
                  type="button"
                  onClick={() => setOnlyFavorites(!onlyFavorites)}
                  className={`flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold transition ${
                    onlyFavorites
                      ? 'border-amber-500/50 bg-amber-500/20 text-amber-700'
                      : 'border-slate-200 bg-white text-slate-500 hover:text-slate-800'
                  }`}
                >
                  <Star className={`h-3.5 w-3.5 ${onlyFavorites ? 'fill-amber-400 text-amber-600' : ''}`} />
                  <span>{t('favorites_only')}</span>
                </button>
              </div>
            </div>

            <div className="flex-1 overflow-y-auto p-4">
              {activeTab === 'live' && (
                <LiveTab s={s} />
              )}

              {activeTab === 'epg' && (
                <EpgTab s={s} />
              )}

              {activeTab === 'tuners' && (
                <TunersTab s={s} />
              )}

              {activeTab === 'playlists' && (
                <PlaylistsTab s={s} />
              )}

              {activeTab === 'settings' && (
                <SettingsTab s={s} />
              )}
            </div>
          </div>
        }
        inspector={
          <OSInspector
            title={t('inspector_title')}
            subtitle={selectedChannel ? selectedChannel.name : t('no_channel_selected')}
            onClose={() => setSelectedChannel(null)}
          >
            {selectedChannel ? (
              <div className="flex flex-col gap-4 text-xs">
                <div className="aspect-video w-full rounded-2xl overflow-hidden bg-white/80 flex items-center justify-center border border-slate-200 p-4">
                  <ChannelLogo url={selectedChannel.logo} name={selectedChannel.name} size="hero" />
                </div>

                <div>
                  <h4 className="font-bold text-slate-900 text-sm">{selectedChannel.name}</h4>
                  <p className="text-cyan-600 text-xs">{selectedChannel.group || t('generic_category')}</p>
                </div>

                <div className="flex flex-col gap-2 rounded-lg border border-slate-200 bg-white/60 p-3">
                  <span className="block text-[10px] font-bold uppercase tracking-wider text-slate-500">
                    {t('on_air_now')}
                  </span>
                  {channelEpg?.now ? (
                    <>
                      <div className="font-semibold text-slate-900">{channelEpg.now.title}</div>
                      <p className="text-[11px] text-slate-500 leading-relaxed">{channelEpg.now.description}</p>
                      {channelEpg.now.progress !== undefined && (
                        <div className="mt-1">
                          <div className="h-1.5 w-full rounded-full bg-slate-100 overflow-hidden">
                            <div
                              className="h-full bg-cyan-400"
                              style={{ width: `${channelEpg.now.progress}%` }}
                            />
                          </div>
                          <span className="text-[10px] text-slate-500 mt-1 block">
                            {channelEpg.now.time_remaining_min} {t('minutes_remaining')}
                          </span>
                        </div>
                      )}
                    </>
                  ) : (
                    <p className="text-[11px] text-slate-500">{t('epg_no_schedule')}</p>
                  )}
                </div>

                {channelEpg?.next && (
                  <div className="flex flex-col gap-1 rounded-lg border border-slate-200 bg-white/40 p-3">
                    <span className="block text-[10px] font-bold uppercase tracking-wider text-slate-500">
                      {t('next_program')}
                    </span>
                    <span className="font-semibold text-slate-800">{channelEpg.next.title}</span>
                    <span className="text-[10px] text-slate-500">{channelEpg.next.genre}</span>
                  </div>
                )}

                <div className="flex flex-col gap-2 pt-2">
                  <button
                    type="button"
                    onClick={() => handlePlayInApp(selectedChannel)}
                    className="flex w-full items-center justify-center gap-1.5 rounded-lg bg-cyan-600 px-3 py-2 text-xs font-bold text-white hover:bg-cyan-500 transition shadow-sm"
                  >
                    <Play className="h-3.5 w-3.5 fill-white" />
                    <span>{t('watch_in_window')}</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => setIsCastOpen(true)}
                    className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/10 px-3 py-2 text-xs font-semibold text-cyan-700 hover:bg-cyan-500/20 transition"
                  >
                    <Cast className="h-3.5 w-3.5 text-cyan-600" />
                    <span>{t('cast_to_selected')}</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => void handleToggleFavorite(selectedChannel)}
                    className="flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs text-slate-600 hover:text-slate-900 transition"
                  >
                    <Star className={`h-3.5 w-3.5 ${selectedChannel.favorite ? 'fill-amber-400 text-amber-600' : ''}`} />
                    <span>{selectedChannel.favorite ? t('remove_favorite') : t('add_favorite')}</span>
                  </button>
                </div>
              </div>
            ) : (
              <div className="flex h-full flex-col items-center justify-center gap-2 p-6 text-center text-slate-500">
                <Tv className="h-10 w-10 text-slate-700" />
                <p className="text-xs">{t('select_channel_for_details')}</p>
              </div>
            )}
          </OSInspector>
        }
        isInspectorOpen={true}
      />

      <CastModal
        isOpen={isCastOpen}
        onClose={() => setIsCastOpen(false)}
        channelName={activeStreamChannel?.name || selectedChannel?.name || ''}
        channelId={activeStreamChannel?.id || selectedChannel?.id || ''}
        channelLogo={activeStreamChannel?.logo || selectedChannel?.logo}
        t={t}
      />
    </div>
  );
};

export default View;
