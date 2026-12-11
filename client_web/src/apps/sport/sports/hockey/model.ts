export interface HockeyModuleProps {
  readonly onOpenTvChannel?: (channelName: string) => void;
}

export interface HockeyTeamStanding {
  readonly rank: number;
  readonly name: string;
  readonly abbr: string;
  readonly division: string;
  readonly gp: number;
  readonly w: number;
  readonly l: number;
  readonly otl: number;
  readonly pts: number;
  readonly gf: number;
  readonly ga: number;
  readonly diff: number;
}

export interface HockeyMatch {
  readonly id: string;
  readonly home: string;
  readonly away: string;
  readonly homeScore: number;
  readonly awayScore: number;
  readonly status: 'pre' | 'in' | 'post';
  readonly period: string;
  readonly clock: string;
  readonly venue: string;
  readonly tv: string;
  readonly powerPlay?: string;
  readonly goals: readonly { period: string; minute: string; player: string; team: string; type?: string }[];
  readonly sogHome: number;
  readonly sogAway: number;
}
