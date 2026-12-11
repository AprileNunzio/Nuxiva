import React from 'react';
import { ChannelLogo } from './ChannelLogo';
import { Play, RefreshCw } from 'lucide-react';
import { IptvState } from './useIptvView';

export const EpgTab: React.FC<{ readonly s: IptvState }> = ({ s }) => {
  const { t, setSelectedChannel, channelEpg, tvSettings, epgRefreshing, epgStatusMessage, handleRefreshEpgNow, handlePlayInApp, channelRows } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between rounded-xl border border-slate-200 bg-white/50 p-4">
        <div>
          <h3 className="text-sm font-bold text-slate-900 mb-1">{t('epg_title')}</h3>
          <p className="text-xs text-slate-500">{t('epg_description')}</p>
        </div>
        {tvSettings.epg_url && (
          <button
            type="button"
            disabled={epgRefreshing}
            onClick={handleRefreshEpgNow}
            className="flex items-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/10 px-3 py-1.5 text-xs font-semibold text-cyan-700 hover:bg-cyan-500/20 transition disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${epgRefreshing ? 'animate-spin' : ''}`} />
            <span>{t('refresh')}</span>
          </button>
        )}
      </div>

      {epgStatusMessage && (
        <div className="rounded-lg bg-cyan-950/40 border border-cyan-500/30 px-3 py-2 text-xs text-cyan-700">
          {epgStatusMessage}
        </div>
      )}

      <div className="flex flex-col gap-3">
        {channelRows.slice(0, 30).map((channel) => (
          <div
            key={channel.id}
            onClick={() => setSelectedChannel(channel)}
            className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 rounded-xl border border-slate-200/80 bg-white/60 p-3 hover:border-slate-300 transition cursor-pointer"
          >
            <div className="flex items-center gap-3 min-w-[200px]">
              <ChannelLogo url={channel.logo} name={channel.name} size="sm" />
              <div>
                <h4 className="text-xs font-bold text-slate-900">{channel.name}</h4>
                <span className="text-[10px] text-cyan-600">{channel.group || 'TV'}</span>
              </div>
            </div>

            <div className="flex-1 flex flex-col gap-1 max-w-lg">
              <div className="flex items-center justify-between text-[11px]">
                <span className="font-semibold text-slate-800">
                  {channelEpg?.channel_id === channel.id && channelEpg.now
                    ? channelEpg.now.title
                    : t('live_broadcast_title', { name: channel.name })}
                </span>
                <span className="text-slate-500 text-[10px]">
                  {channelEpg?.channel_id === channel.id && channelEpg.now?.time_remaining_min
                    ? `${channelEpg.now.time_remaining_min} min rimasti`
                    : 'In diretta'}
                </span>
              </div>
              <div className="h-1.5 w-full rounded-full bg-slate-100 overflow-hidden">
                <div
                  className="h-full bg-gradient-to-r from-cyan-500 to-blue-500"
                  style={{
                    width: `${
                      channelEpg?.channel_id === channel.id && channelEpg.now?.progress
                        ? channelEpg.now.progress
                        : 50
                    }%`,
                  }}
                />
              </div>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  handlePlayInApp(channel);
                }}
                className="flex items-center gap-1.5 rounded-lg bg-cyan-600 px-3 py-1.5 text-xs font-bold text-white hover:bg-cyan-500 transition"
              >
                <Play className="h-3.5 w-3.5 fill-white" />
                <span>{t('tune')}</span>
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
};
