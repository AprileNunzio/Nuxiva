import { useCallback, useEffect, useState } from 'react';
import { reportError } from '../../../shared/errors/errorBus';
import { Layout, TemplateLibrary, WidgetInfo, deleteTemplate, fetchLibrary, fetchWidgets, saveTemplate } from '../data/templateApi';

export type SaveStatus = 'idle' | 'saving' | 'saved' | 'failed';

export interface LibraryHandle {
  readonly library: TemplateLibrary | null;
  readonly widgets: readonly WidgetInfo[];
  readonly status: SaveStatus;
  readonly save: (id: string, name: string, layout: Layout) => Promise<boolean>;
  readonly remove: (id: string) => Promise<boolean>;
}

export function useTemplateLibrary(): LibraryHandle {
  const [library, setLibrary] = useState<TemplateLibrary | null>(null);
  const [widgets, setWidgets] = useState<readonly WidgetInfo[]>([]);
  const [status, setStatus] = useState<SaveStatus>('idle');

  useEffect(() => {
    const controller = new AbortController();
    fetchLibrary(controller.signal)
      .then(setLibrary)
      .catch((cause: unknown) => {
        if (!controller.signal.aborted) reportError('node_display_unavailable', cause);
      });
    fetchWidgets(controller.signal)
      .then(setWidgets)
      .catch(() => undefined);
    return () => controller.abort();
  }, []);

  const run = useCallback(async (action: () => Promise<TemplateLibrary>): Promise<boolean> => {
    setStatus('saving');
    try {
      setLibrary(await action());
      setStatus('saved');
      return true;
    } catch (cause) {
      setStatus('failed');
      reportError('node_display_unavailable', cause);
      return false;
    }
  }, []);

  const save = useCallback((id: string, name: string, layout: Layout) => run(() => saveTemplate(id, name, layout)), [run]);
  const remove = useCallback((id: string) => run(() => deleteTemplate(id)), [run]);

  return { library, widgets, status, save, remove };
}
