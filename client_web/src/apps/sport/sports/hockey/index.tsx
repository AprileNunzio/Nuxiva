import React from 'react';
import { StepNavigator } from '../../StepNavigator';
import { PersonPicker } from '../../person/PersonPicker';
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
  const { currentStep, setCurrentStep } = s;
  return (
    <div className="flex flex-col gap-4">
      <StepNavigator currentStep={currentStep} onSelectStep={setCurrentStep} />

      <PersonPicker />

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

