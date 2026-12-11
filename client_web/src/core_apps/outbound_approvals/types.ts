export type ItemStatus = 'pending' | 'approved' | 'rejected' | 'executing' | 'executed' | 'failed' | 'expired';

export type StatusFilter = 'pending' | 'done' | 'closed' | 'all';

export interface ApprovalItem {
  readonly id: string;
  readonly channel: string;
  readonly target: string;
  readonly summary: string;
  readonly payload: Readonly<Record<string, unknown>>;
  readonly requested_by: string;
  readonly status: ItemStatus;
  readonly created_at: string;
  readonly expires_at: string;
  readonly decided_by: string | null;
  readonly decided_at: string | null;
  readonly result: Readonly<Record<string, unknown>> | null;
}

export interface ItemList {
  readonly items: readonly ApprovalItem[];
}
