import React, { useEffect, useRef, useState } from 'react';
import Hls from 'hls.js';
import { useScopedI18n } from '../../../shared/i18n/useScopedI18n';
import { adminPath } from '../../../shared/http/basePath';

interface LiveProps {
  readonly camera: string;
  readonly onClose: () => void;
}

export function Live({ camera, onClose }: LiveProps) {
  const { t } = useScopedI18n('subapps/videosorveglianza/argo');
  const ref = useRef<HTMLVideoElement | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const video = ref.current;
    if (!video || !Hls.isSupported()) {
      setFailed(true);
      return undefined;
    }
    const hls = new Hls({
      lowLatencyMode: true,
      liveSyncDurationCount: 2,
      xhrSetup: (xhr) => xhr.setRequestHeader('X-Nuxiva-Request', '1'),
    });
    hls.on(Hls.Events.ERROR, (_, data) => {
      if (data.fatal) setFailed(true);
    });
    hls.loadSource(adminPath(`/api/nvr/v2/live/${encodeURIComponent(camera)}/index.m3u8`));
    hls.attachMedia(video);
    hls.on(Hls.Events.MANIFEST_PARSED, () => void video.play().catch(() => undefined));
    return () => hls.destroy();
  }, [camera]);

  return (
    <div className="flex flex-col gap-2 rounded-2xl border border-outline-variant/60 bg-surface-container p-3">
      <div className="flex items-center justify-between text-xs font-bold">
        <span>{camera}</span>
        <button type="button" onClick={onClose} className="rounded-lg px-2 py-1 hover:bg-surface-container-high">
          {t('live_close')}
        </button>
      </div>
      {failed ? (
        <p role="alert" className="text-xs text-error">{t('live_failed')}</p>
      ) : (
        <video ref={ref} muted playsInline controls className="aspect-video w-full rounded-xl bg-black" />
      )}
    </div>
  );
}
