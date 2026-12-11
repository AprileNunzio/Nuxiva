import React from 'react';
import { Shield, Clock, Target, Zap } from 'lucide-react';
import { HockeyState } from './useHockeyModule';

export const HockeyDetailsStep: React.FC<{ readonly s: HockeyState }> = ({ s }) => {
  return (
    <div className="flex flex-col gap-4">
      <div className="rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <h3 className="text-sm font-bold text-slate-900 mb-1">Dettagli di Gara & Widget Tattici Hockey</h3>
        <p className="text-xs text-slate-600">
          Analisi approfondita: tracciatore dei periodi, mappa tiri sul ghiaccio (Slot/Point) e duello tra portieri.
        </p>
      </div>

      <div className="grid grid-cols-1 cq-md:grid-cols-2 gap-4">
        <div className="rounded-2xl border border-slate-200 bg-white/90 p-5 shadow-md flex flex-col justify-between">
          <div>
            <div className="flex items-center justify-between border-b border-slate-200 pb-3 mb-3">
              <div className="flex items-center gap-2">
                <Clock className="h-4 w-4 text-cyan-600" />
                <h4 className="text-xs font-bold text-slate-900">Period & Penalty Tracker HUD</h4>
              </div>
              <span className="text-[10px] font-mono text-emerald-600 font-bold bg-emerald-500/20 px-2 py-0.5 rounded-full">
                3° PERIODO (P3)
              </span>
            </div>

            <div className="flex flex-col gap-3">
              <div className="flex items-center justify-between text-xs">
                <span className="text-slate-500">Progresso Match (60:00 Reg.)</span>
                <span className="font-mono font-bold text-slate-900">54:22 / 60:00</span>
              </div>

              <div className="grid grid-cols-3 gap-1.5 h-3 rounded-full bg-slate-50 p-0.5 overflow-hidden border border-slate-200">
                <div className="h-full bg-cyan-500 rounded-sm" title="P1: Concluso" />
                <div className="h-full bg-cyan-500 rounded-sm" title="P2: Concluso" />
                <div className="h-full bg-amber-400 rounded-sm animate-pulse" title="P3: In corso" />
              </div>

              <div className="mt-2 rounded-xl border border-amber-500/40 bg-amber-950/20 p-3 flex items-center justify-between">
                <div className="flex items-center gap-2.5">
                  <Zap className="h-5 w-5 text-amber-600 animate-bounce" />
                  <div>
                    <span className="text-xs font-bold text-amber-800 block">Power Play 5v4 Rangers</span>
                    <span className="text-[10px] text-slate-500">Penalità minore: 2 min per Slashing (Bruins)</span>
                  </div>
                </div>
                <span className="text-sm font-mono font-black text-amber-700">01:18</span>
              </div>
            </div>
          </div>

          <div className="mt-4 pt-3 border-t border-slate-200 flex justify-between text-[11px] text-slate-500">
            <span>Timeout Rangers: 1/1</span>
            <span>Timeout Bruins: 1/1</span>
          </div>
        </div>

        <div className="rounded-2xl border border-slate-200 bg-white/90 p-5 shadow-md flex flex-col justify-between">
          <div>
            <div className="flex items-center justify-between border-b border-slate-200 pb-3 mb-3">
              <div className="flex items-center gap-2">
                <Target className="h-4 w-4 text-cyan-600" />
                <h4 className="text-xs font-bold text-slate-900">Rink Shot Map & Distribuzione Tiri</h4>
              </div>
              <span className="text-[11px] font-mono text-cyan-600">28 vs 25 SOG</span>
            </div>

            <div className="relative h-36 rounded-xl border border-cyan-800/40 bg-gradient-to-r from-cyan-950/40 via-slate-50 to-cyan-950/40 p-2 flex items-center justify-between overflow-hidden">
              <div className="absolute left-6 top-0 bottom-0 w-0.5 bg-rose-500/50" />
              <div className="absolute left-1/3 top-0 bottom-0 w-1 bg-blue-600/60" />
              <div className="absolute left-1/2 top-0 bottom-0 w-1 bg-rose-600/80" />
              <div className="absolute right-1/3 top-0 bottom-0 w-1 bg-blue-600/60" />
              <div className="absolute right-6 top-0 bottom-0 w-0.5 bg-rose-500/50" />

              <div className="relative z-10 flex flex-col items-center justify-center p-2 rounded-lg bg-white/80 border border-slate-300 text-center">
                <span className="text-[10px] text-slate-500">High Slot</span>
                <span className="text-xs font-bold text-cyan-700 font-mono">11 tiri</span>
              </div>
              <div className="relative z-10 flex flex-col items-center justify-center p-2 rounded-lg bg-white/80 border border-slate-300 text-center">
                <span className="text-[10px] text-slate-500">Low Slot (Gabbia)</span>
                <span className="text-xs font-bold text-emerald-600 font-mono">9 tiri (2 gol)</span>
              </div>
              <div className="relative z-10 flex flex-col items-center justify-center p-2 rounded-lg bg-white/80 border border-slate-300 text-center">
                <span className="text-[10px] text-slate-500">Point (Blue Line)</span>
                <span className="text-xs font-bold text-purple-600 font-mono">8 tiri (1 gol)</span>
              </div>
            </div>
          </div>

          <div className="mt-3 text-[11px] text-slate-500 flex justify-between">
            <span>Efficienza di realizzazione: 10.7%</span>
            <span>Tiri respinti dalla difesa: 14</span>
          </div>
        </div>

        <div className="rounded-2xl border border-slate-200 bg-white/90 p-5 shadow-md cq-md:col-span-2">
          <div className="flex items-center justify-between border-b border-slate-200 pb-3 mb-4">
            <div className="flex items-center gap-2">
              <Shield className="h-4 w-4 text-cyan-600" />
              <h4 className="text-xs font-bold text-slate-900">Goaltender Duel (Duello tra Portieri)</h4>
            </div>
            <span className="text-xs text-slate-500">Statistiche Parate e Save Percentage (SV%)</span>
          </div>

          <div className="grid grid-cols-1 cq-sm:grid-cols-2 gap-4">
            <div className="p-3.5 rounded-xl border border-slate-200 bg-slate-50/60 flex items-center justify-between">
              <div className="flex items-center gap-3">
                <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-cyan-950 border border-cyan-800 font-mono font-bold text-cyan-700 text-xs">
                  #31
                </div>
                <div>
                  <h5 className="text-xs font-bold text-slate-900">Igor Shesterkin</h5>
                  <span className="text-[10px] text-slate-500">New York Rangers</span>
                </div>
              </div>
              <div className="text-right font-mono">
                <span className="text-sm font-bold text-emerald-600 block">.920 SV%</span>
                <span className="text-[10px] text-slate-500">23 Parate / 25 Tiri</span>
              </div>
            </div>

            <div className="p-3.5 rounded-xl border border-slate-200 bg-slate-50/60 flex items-center justify-between">
              <div className="flex items-center gap-3">
                <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-amber-950 border border-amber-800 font-mono font-bold text-amber-700 text-xs">
                  #1
                </div>
                <div>
                  <h5 className="text-xs font-bold text-slate-900">Jeremy Swayman</h5>
                  <span className="text-[10px] text-slate-500">Boston Bruins</span>
                </div>
              </div>
              <div className="text-right font-mono">
                <span className="text-sm font-bold text-cyan-600 block">.893 SV%</span>
                <span className="text-[10px] text-slate-500">25 Parate / 28 Tiri</span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
