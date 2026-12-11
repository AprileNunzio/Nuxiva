import React from 'react';
import { StepNavigator } from '../../StepNavigator';
import { Check } from 'lucide-react';
import { FootballModuleProps } from './model';
import { useFootballModule } from './useFootballModule';
import { FootballCompetitionStep } from './FootballCompetitionStep';
import { FootballDetailsStep } from './FootballDetailsStep';
import { FootballFavoritesStep } from './FootballFavoritesStep';
import { FootballScheduleStep } from './FootballScheduleStep';
import { FootballStandingsStep } from './FootballStandingsStep';
import { FootballTvStep } from './FootballTvStep';

export const FootballModule: React.FC<FootballModuleProps> = (props) => {
  const s = useFootballModule(props);
  const { currentStep, setCurrentStep, saveSuccess } = s;
  return (
    <div className="flex flex-col gap-4">
      <StepNavigator currentStep={currentStep} onSelectStep={setCurrentStep} />

      {saveSuccess && (
        <div className="flex items-center gap-2 rounded-xl border border-emerald-500/40 bg-emerald-950/40 px-4 py-2.5 text-xs font-semibold text-emerald-700">
          <Check className="h-4 w-4 text-emerald-600" />
          <span>Impostazioni e preferenze salvate con successo nel profilo di casa!</span>
        </div>
      )}

      {currentStep === 'competition' && (
        <FootballCompetitionStep s={s} />
      )}

      {currentStep === 'schedule' && (
        <FootballScheduleStep s={s} />
      )}

      {currentStep === 'standings' && (
        <FootballStandingsStep s={s} />
      )}

      {currentStep === 'details' && (
        <FootballDetailsStep s={s} />
      )}

      {currentStep === 'tv_stream' && (
        <FootballTvStep s={s} />
      )}

      {currentStep === 'favorites' && (
        <FootballFavoritesStep s={s} />
      )}
    </div>
  );
};

