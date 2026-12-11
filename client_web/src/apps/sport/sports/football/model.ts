import { SportTeam } from '../../api';

export interface FootballModuleProps {
  readonly onOpenTvChannel?: (channelName: string) => void;
}

export const SERIE_A_TEAMS_FALLBACK: SportTeam[] = [
  { id: '1', name: 'Atalanta', short: 'Atalanta', abbr: 'ATA' },
  { id: '2', name: 'Bologna', short: 'Bologna', abbr: 'BOL' },
  { id: '3', name: 'Cagliari', short: 'Cagliari', abbr: 'CAG' },
  { id: '4', name: 'Como', short: 'Como', abbr: 'COM' },
  { id: '5', name: 'Empoli', short: 'Empoli', abbr: 'EMP' },
  { id: '6', name: 'Fiorentina', short: 'Fiorentina', abbr: 'FIO' },
  { id: '7', name: 'Genoa', short: 'Genoa', abbr: 'GEN' },
  { id: '8', name: 'Hellas Verona', short: 'Verona', abbr: 'VER' },
  { id: '9', name: 'Inter', short: 'Inter', abbr: 'INT' },
  { id: '10', name: 'Juventus', short: 'Juventus', abbr: 'JUV' },
  { id: '11', name: 'Lazio', short: 'Lazio', abbr: 'LAZ' },
  { id: '12', name: 'Lecce', short: 'Lecce', abbr: 'LEC' },
  { id: '13', name: 'Milan', short: 'Milan', abbr: 'MIL' },
  { id: '14', name: 'Monza', short: 'Monza', abbr: 'MON' },
  { id: '15', name: 'Napoli', short: 'Napoli', abbr: 'NAP' },
  { id: '16', name: 'Parma', short: 'Parma', abbr: 'PAR' },
  { id: '17', name: 'Roma', short: 'Roma', abbr: 'ROM' },
  { id: '18', name: 'Torino', short: 'Torino', abbr: 'TOR' },
  { id: '19', name: 'Udinese', short: 'Udinese', abbr: 'UDI' },
  { id: '20', name: 'Venezia', short: 'Venezia', abbr: 'VEN' },
];
