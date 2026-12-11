import React from 'react';
import { Empty } from '../shared/kit';
import { ChannelLogo } from './ChannelLogo';
import { Star, Play, Volume2, VolumeX, Maximize2, RefreshCw, AlertTriangle, Cast, ChevronLeft, ChevronRight } from 'lucide-react';
import { IptvState } from './useIptvView';

export const LiveTab: React.FC<{ readonly s: IptvState }> = ({ s }) => {
  const { t, setActiveTab, selectedChannel, setSelectedChannel, activeStreamChannel, streamError, aspectRatio, setAspectRatio, isMuted, setIsMuted, videoRef, hlsError, streamLoading, setIsCastOpen, setPage, pageSize, setPageSize, totalChannels, totalPages, currentPage, handleToggleFavorite, handlePlayInApp, handleStopAll, data, channelRows } = s;
  return (
    <div className="flex flex-col gap-4">
      {activeStreamChannel && (
        <div className="relative rounded-2xl overflow-hidden border border-slate-300/80 bg-black shadow-2xl">
          {streamError || hlsError ? (
            <div className="flex flex-col items-center justify-center p-8 text-center bg-rose-950/40 border border-rose-500/50 rounded-2xl m-2">
              <AlertTriangle className="h-10 w-10 text-rose-600 mb-2 animate-bounce" />
              <h4 className="text-sm font-bold text-slate-900 mb-1">Errore Riproduzione</h4>
              <p className="text-xs text-rose-800 max-w-md mb-4">{streamError || hlsError}</p>
              {(streamError || hlsError || '').includes('VPN') ? (
                <button
                  type="button"
                  onClick={() => setActiveTab('settings')}
                  className="rounded-xl bg-gradient-to-r from-rose-600 to-rose-500 px-5 py-2 text-xs font-bold text-white shadow-lg shadow-rose-600/30 hover:brightness-110 transition"
                >
                  Configura Connessione VPN
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => handlePlayInApp(activeStreamChannel)}
                  className="rounded-xl bg-slate-100 border border-slate-300 px-4 py-2 text-xs font-semibold text-slate-800 hover:bg-slate-200 transition"
                >
                  Riprova Connessione
                </button>
              )}
            </div>
          ) : (
            <div
              className={`relative w-full bg-black flex items-center justify-center ${
                aspectRatio === '16/9'
                  ? 'aspect-video'
                  : aspectRatio === '4/3'
                  ? 'aspect-[4/3]'
                  : 'h-96'
              }`}
            >
              {streamLoading && (
                <div className="absolute inset-0 z-20 flex flex-col items-center justify-center bg-black/60 backdrop-blur-sm">
                  <RefreshCw className="h-8 w-8 text-cyan-600 animate-spin mb-2" />
                  <span className="text-xs font-medium text-slate-600">Connessione allo stream HLS in corso...</span>
                </div>
              )}
              <video
                ref={videoRef}
                controls
                muted={isMuted}
                className={`h-full w-full ${
                  aspectRatio === 'cover' ? 'object-cover' : 'object-contain'
                }`}
              />
            </div>
          )}

          <div className="flex items-center justify-between border-t border-slate-200 bg-white/90 px-4 py-3">
            <div className="flex items-center gap-3">
              <ChannelLogo url={activeStreamChannel.logo} name={activeStreamChannel.name} size="sm" />
              <div>
                <div className="flex items-center gap-2">
                  <span className="text-sm font-bold text-slate-900">{activeStreamChannel.name}</span>
                  <span className="flex items-center gap-1 rounded-full bg-emerald-500/20 border border-emerald-500/30 px-2 py-0.5 text-[10px] font-bold text-emerald-600">
                    <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-ping" />
                    LIVE HLS
                  </span>
                </div>
                <span className="text-[11px] text-slate-500">
                  {activeStreamChannel.group || t('generic_category')}
                </span>
              </div>
            </div>

            <div className="flex items-center gap-2">
              <select
                value={aspectRatio}
                onChange={(e) => setAspectRatio(e.target.value as any)}
                className="rounded-lg border border-slate-300 bg-slate-100 px-2.5 py-1 text-xs text-slate-800 focus:outline-none"
              >
                <option value="16/9">16:9</option>
                <option value="4/3">4:3</option>
                <option value="cover">Riempi</option>
              </select>

              <button
                type="button"
                onClick={() => setIsMuted(!isMuted)}
                className="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-900 transition"
              >
                {isMuted ? <VolumeX className="h-4 w-4 text-rose-600" /> : <Volume2 className="h-4 w-4" />}
              </button>

              <button
                type="button"
                onClick={() => setIsCastOpen(true)}
                className="rounded-lg p-1.5 text-cyan-600 hover:bg-slate-100 hover:text-cyan-700 transition"
                title="Trasmetti su Dispositivo (Chromecast, Sonos, Bose, Smart TV)"
              >
                <Cast className="h-4 w-4" />
              </button>

              <button
                type="button"
                onClick={() => {
                  if (videoRef.current?.requestFullscreen) {
                    void videoRef.current.requestFullscreen();
                  }
                }}
                className="rounded-lg p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-900 transition"
                title={t('fullscreen')}
              >
                <Maximize2 className="h-4 w-4" />
              </button>

              <button
                type="button"
                onClick={handleStopAll}
                className="ml-2 rounded-xl bg-rose-600/80 hover:bg-rose-600 px-3 py-1.5 text-xs font-bold text-white shadow-md shadow-rose-600/30 transition"
              >
                {t('close_player')}
              </button>
            </div>
          </div>
        </div>
      )}

      {totalChannels > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white/70 px-4 py-2.5 text-xs text-slate-600">
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-bold text-slate-900">
              {t('total_channels', { count: totalChannels })}
            </span>
            <span className="text-slate-500">|</span>
            <div className="flex items-center gap-1">
              {[60, 120].map((sz) => (
                <button
                  key={sz}
                  type="button"
                  onClick={() => setPageSize(sz)}
                  className={`rounded-lg px-2.5 py-1 font-semibold transition ${
                    pageSize === sz
                      ? 'bg-cyan-500 text-slate-950 font-bold shadow-sm'
                      : 'bg-slate-100/80 text-slate-600 hover:bg-slate-100 hover:text-slate-900'
                  }`}
                >
                  {t('per_page', { count: sz })}
                </button>
              ))}
              <button
                type="button"
                onClick={() => setPageSize(0)}
                className={`rounded-lg px-2.5 py-1 font-semibold transition ${
                  pageSize === 0
                    ? 'bg-cyan-500 text-slate-950 font-bold shadow-sm'
                    : 'bg-slate-100/80 text-slate-600 hover:bg-slate-100 hover:text-slate-900'
                }`}
              >
                {t('all_channels_btn', { total: totalChannels })}
              </button>
            </div>
          </div>

          {pageSize > 0 && totalPages > 1 && (
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={currentPage <= 1}
                onClick={() => setPage((p) => Math.max(1, p - 1))}
                className="flex items-center gap-1 rounded-lg border border-slate-300 bg-slate-100 px-2.5 py-1 font-medium text-slate-800 transition hover:bg-slate-200 hover:text-slate-900 disabled:opacity-40 disabled:cursor-not-allowed"
              >
                <ChevronLeft className="h-3.5 w-3.5" />
                <span>{t('page_prev')}</span>
              </button>
              <span className="font-semibold text-cyan-700 px-1">
                {t('page_info', { page: currentPage, pages: totalPages })}
              </span>
              <button
                type="button"
                disabled={currentPage >= totalPages}
                onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
                className="flex items-center gap-1 rounded-lg border border-slate-300 bg-slate-100 px-2.5 py-1 font-medium text-slate-800 transition hover:bg-slate-200 hover:text-slate-900 disabled:opacity-40 disabled:cursor-not-allowed"
              >
                <span>{t('page_next')}</span>
                <ChevronRight className="h-3.5 w-3.5" />
              </button>
            </div>
          )}
        </div>
      )}

      {channelRows.length === 0 ? (
        <div className="py-12 text-center">
          <Empty>
            {data?.count === 0 ? t('no_channels_add_playlist') : t('no_channels_found')}
          </Empty>
        </div>
      ) : (
        <>
          <div className="grid grid-cols-1 gap-3 cq-sm:grid-cols-2 cq-md:grid-cols-3 cq-lg:grid-cols-4 cq-xl:grid-cols-5">
            {channelRows.map((channel, idx) => (
              <div
                key={channel.id}
                onClick={() => setSelectedChannel(channel)}
                className={`group relative flex flex-col justify-between overflow-hidden rounded-2xl border p-3.5 transition-all duration-200 cursor-pointer ${
                  selectedChannel?.id === channel.id
                    ? 'border-cyan-500/80 bg-gradient-to-b from-cyan-950/30 to-slate-50/90 shadow-lg shadow-cyan-500/10 ring-1 ring-cyan-500/50'
                    : 'border-slate-850 bg-white/60 hover:border-slate-300 hover:bg-slate-100/80 hover:shadow-md'
                }`}
              >
                <div className="flex items-start justify-between gap-3">
                  <ChannelLogo url={channel.logo} name={channel.name} size="md" />

                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleToggleFavorite(channel);
                      }}
                      className={`rounded-lg p-1.5 text-slate-400 hover:bg-slate-800 hover:text-amber-400 transition ${
                        channel.favorite ? 'text-amber-600' : ''
                      }`}
                      title={t('favorite')}
                    >
                      <Star className={`h-4 w-4 ${channel.favorite ? 'fill-amber-400' : ''}`} />
                    </button>
                  </div>
                </div>

                <div className="mt-2.5">
                  <h4 className="text-xs font-bold text-slate-900 truncate group-hover:text-cyan-700 transition">
                    {channel.name}
                  </h4>
                  <p className="text-[10px] text-slate-500 truncate mt-0.5">
                    {channel.group || t('generic_category')}
                  </p>
                </div>

                <div className="mt-3 flex items-center justify-between gap-1 border-t border-slate-200/80 pt-2">
                  <span className="text-[10px] font-mono text-slate-500">
                    LCN {pageSize > 0 ? (currentPage - 1) * pageSize + idx + 1 : idx + 1}
                  </span>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      handlePlayInApp(channel);
                    }}
                    className="flex items-center gap-1 rounded-md bg-cyan-500/20 px-2 py-1 text-[10px] font-bold text-cyan-700 hover:bg-cyan-500/30 transition"
                  >
                    <Play className="h-3 w-3 fill-cyan-400" />
                    <span>{t('watch')}</span>
                  </button>
                </div>
              </div>
            ))}
          </div>

          {pageSize > 0 && totalPages > 1 && (
            <div className="mt-4 flex items-center justify-center gap-3 rounded-xl border border-slate-200 bg-white/60 p-3 text-xs">
              <button
                type="button"
                disabled={currentPage <= 1}
                onClick={() => setPage((p) => Math.max(1, p - 1))}
                className="flex items-center gap-1 rounded-lg border border-slate-300 bg-slate-100 px-3 py-1.5 font-medium text-slate-800 transition hover:bg-slate-200 hover:text-slate-900 disabled:opacity-40 disabled:cursor-not-allowed"
              >
                <ChevronLeft className="h-4 w-4" />
                <span>{t('page_prev')}</span>
              </button>
              <span className="font-bold text-cyan-700 px-2">
                {t('page_info', { page: currentPage, pages: totalPages })}
              </span>
              <button
                type="button"
                disabled={currentPage >= totalPages}
                onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
                className="flex items-center gap-1 rounded-lg border border-slate-300 bg-slate-100 px-3 py-1.5 font-medium text-slate-800 transition hover:bg-slate-200 hover:text-slate-900 disabled:opacity-40 disabled:cursor-not-allowed"
              >
                <span>{t('page_next')}</span>
                <ChevronRight className="h-4 w-4" />
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
};
