import React from 'react';
import { StepNavigator } from '../../StepNavigator';
import { Check } from 'lucide-react';
import { HockeyModuleProps } from './model';
import { useHockeyModule } from './useHockeyModule';
import { HockeyCompetitionStep } from './HockeyCompetitionStep';
import { HockeyDetailsStep } from './HockeyDetailsStep';
import { HockeyFavoritesStep } from './HockeyFavoritesStep';
import { HockeyScheduleStep } from './HockeyScheduleStep';
import { HockeyStandingsStep } from './HockeyStandingsStep';
import { HockeyTvStep } from './HockeyTvStep';

export const HockeyModule: React.FC<HockeyModuleProps> = (props) => {
  const s = useHockeyModule(props);
  const { currentStep, setCurrentStep, saveSuccess } = s;
  return (
    <div className="flex flex-col gap-4">
      <StepNavigator currentStep={currentStep} onSelectStep={setCurrentStep} />

      {saveSuccess && (
        <div className="flex items-center gap-2 rounded-xl border border-emerald-500/40 bg-emerald-950/40 px-4 py-2.5 text-xs font-semibold text-emerald-700">
          <Check className="h-4 w-4 text-emerald-600" />
          <span>Preferenze Hockey salvate stabilmente su Nuxiva!</span>
        </div>
      )}

      {currentStep === 'competition' && (
        <HockeyCompetitionStep s={s} />
      )}

      {currentStep === 'schedule' && (
        <HockeyScheduleStep s={s} />
      )}

      {currentStep === 'standings' && (
        <HockeyStandingsStep s={s} />
      )}

      {currentStep === 'details' && (
        <HockeyDetailsStep s={s} />
      )}

      {currentStep === 'tv_stream' && (
        <HockeyTvStep s={s} />
      )}

      {currentStep === 'favorites' && (
        <HockeyFavoritesStep s={s} />
      )}
    </div>
  );
};

