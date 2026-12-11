import React from 'react';
import { UploadCloud } from 'lucide-react';
import { MusicState } from './useMusicView';

export const UploadTab: React.FC<{ readonly s: MusicState }> = ({ s }) => {
  const { t, uploadStatus, uploadProgress, openUploadPicker } = s;
  return (
    <div className="flex flex-col items-center justify-center gap-6 rounded-2xl border border-slate-200 bg-white/50 p-8 text-center max-w-xl mx-auto my-auto">
      <div className="rounded-2xl bg-sky-500/10 p-5 text-sky-600">
        <UploadCloud className="h-12 w-12" />
      </div>
      <div>
        <h3 className="text-base font-bold text-slate-900">{t('upload_title')}</h3>
        <p className="text-xs text-slate-500 mt-1 max-w-md">{t('drop_hint')}</p>
      </div>

      <button
        type="button"
        onClick={openUploadPicker}
        className="rounded-lg bg-sky-500 px-5 py-2.5 text-xs font-bold text-slate-950 hover:bg-sky-400 transition"
      >
        {t('browse_files')}
      </button>

      {uploadStatus && (
        <div className="w-full rounded-xl border border-sky-500/30 bg-sky-500/10 p-3 text-xs text-sky-800">
          <span>{uploadStatus}</span>
          {uploadProgress !== null && (
            <div className="mt-2 h-1.5 w-full rounded-full bg-slate-100 overflow-hidden">
              <div
                className="h-full bg-sky-400 transition-all duration-300"
                style={{ width: `${uploadProgress}%` }}
              />
            </div>
          )}
        </div>
      )}
    </div>
  );
};
