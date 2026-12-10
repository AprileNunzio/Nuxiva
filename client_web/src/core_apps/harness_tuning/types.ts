export type ItemStatus = 'pending' | 'approved' | 'rejected';

export type StatusFilter = ItemStatus | 'all';

export interface HarnessItem {
  readonly id: string;
  readonly domain: string;
  readonly component: string;
  readonly name: string;
  readonly op: 'set' | 'remove';
  readonly content: string | null;
  readonly rationale: string;
  readonly status: ItemStatus;
  readonly created_at: string;
  readonly decided_by: string | null;
  readonly decided_at: string | null;
}

export interface ItemList {
  readonly items: readonly HarnessItem[];
}

export interface IngestResult {
  readonly accepted: number;
  readonly rejected: number;
  readonly deferred: number;
}
