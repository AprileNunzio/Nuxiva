import React from 'react';
import { FootballState } from './useFootballModule';

export const FootballCompetitionStep: React.FC<{ readonly s: FootballState }> = ({ s }) => {
  const { setCurrentStep, selectedLeague, setSelectedLeague, leagues } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <h3 className="text-sm font-bold text-slate-900 mb-1">Campionati e Coppe Ufficiali</h3>
        <p className="text-xs text-slate-600">
          Seleziona la competizione per consultare tutte le squadre, la classifica reale e il calendario delle partite.
        </p>
      </div>

      <div className="grid grid-cols-1 gap-3 cq-sm:grid-cols-2 cq-md:grid-cols-3">
        {leagues.map((lg) => (
          <div
            key={lg.code}
            onClick={() => {
              setSelectedLeague(lg.code);
              setCurrentStep('schedule');
            }}
            className={`flex items-center justify-between p-4 rounded-2xl border transition-all cursor-pointer ${
              selectedLeague === lg.code
                ? 'border-cyan-500/80 bg-gradient-to-r from-cyan-950/40 to-slate-50 shadow-md ring-1 ring-cyan-500/40'
                : 'border-slate-200 bg-white/80 hover:border-slate-300 hover:bg-slate-100'
            }`}
          >
            <div className="flex items-center gap-3">
              <span className="text-3xl filter drop-shadow">{lg.flag}</span>
              <div>
                <h4 className="text-sm font-bold text-slate-900">{lg.name}</h4>
                <span className="text-xs text-slate-500">{lg.count} squadre iscritte</span>
              </div>
            </div>
            <button
              type="button"
              className="rounded-xl bg-cyan-600/20 border border-cyan-500/30 px-3 py-1.5 text-xs font-bold text-cyan-700 hover:bg-cyan-600/30 transition"
            >
              Esplora
            </button>
          </div>
        ))}
      </div>
    </div>
  );
};
