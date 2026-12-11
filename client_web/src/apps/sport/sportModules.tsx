import React from 'react';
import { SportId } from './types';
import { FootballModule } from './sports/football';
import { Formula1Module } from './sports/formula1';
import { MotogpModule } from './sports/motogp';
import { BasketballModule } from './sports/basketball';
import { TennisModule } from './sports/tennis';
import { VolleyballModule } from './sports/volleyball';
import { CyclingModule } from './sports/cycling';
import { CombatModule } from './sports/combat';
import { RugbyModule } from './sports/rugby';
import { NflModule } from './sports/nfl';
import { BaseballModule } from './sports/baseball';
import { AthleticsModule } from './sports/athletics';
import { HockeyModule } from './sports/hockey';

export interface SportModuleProps {
  readonly onOpenTvChannel: (channelName: string) => void;
}

export const SPORT_MODULES: Readonly<Record<SportId, React.ComponentType<SportModuleProps>>> = {
  football: FootballModule,
  formula1: Formula1Module,
  motogp: MotogpModule,
  basketball: BasketballModule,
  tennis: TennisModule,
  volleyball: VolleyballModule,
  cycling: CyclingModule,
  combat: CombatModule,
  rugby: RugbyModule,
  nfl: NflModule,
  baseball: BaseballModule,
  athletics: AthleticsModule,
  hockey: HockeyModule,
};
