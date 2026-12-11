import { ApprovalItem, ItemStatus, StatusFilter } from './types';

export const FILTERS: readonly StatusFilter[] = ['pending', 'done', 'closed', 'all'];

const CLOSED: ReadonlySet<ItemStatus> = new Set(['rejected', 'failed', 'expired']);
const DONE: ReadonlySet<ItemStatus> = new Set(['approved', 'executing', 'executed']);

export const matches = (item: ApprovalItem, filter: StatusFilter): boolean =>
  filter === 'all' || (filter === 'pending' && item.status === 'pending') || (filter === 'done' && DONE.has(item.status)) || (filter === 'closed' && CLOSED.has(item.status));

export const tone = (status: ItemStatus): 'emerald' | 'rose' | 'amber' | 'cyan' => {
  if (status === 'executed') {
    return 'emerald';
  }
  if (CLOSED.has(status)) {
    return 'rose';
  }
  return status === 'pending' ? 'amber' : 'cyan';
};

export const preview = (payload: Readonly<Record<string, unknown>>, limit: number): string => {
  const texts = Array.isArray(payload.posts) ? payload.posts : [payload.text ?? payload.body_text ?? payload.question ?? ''];
  return texts.map((entry) => String(entry)).join('\n\n').slice(0, limit);
};
