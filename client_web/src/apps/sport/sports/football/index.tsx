import React from 'react';
import { StepNavigator } from '../../StepNavigator';
import { PersonPicker } from '../../person/PersonPicker';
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
  const { currentStep, setCurrentStep } = s;
  return (
    <div className="flex flex-col gap-4">
      <StepNavigator currentStep={currentStep} onSelectStep={setCurrentStep} />

      <PersonPicker />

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

