import React, { useEffect, useState } from 'react';
import { LayoutTemplate } from 'lucide-react';
import { ModuleFrame, Panel } from '../../node_apps/shared/components/ModuleFrame';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { LayoutEditor } from './components/LayoutEditor';
import { Layout, SLUG, defaultLayout, slugify } from './data/templateApi';
import { useTemplateLibrary } from './hooks/useTemplateLibrary';

interface Draft {
  readonly id: string;
  readonly name: string;
  readonly layout: Layout;
  readonly fresh: boolean;
}

const button = 'min-h-[2.75rem] rounded-xl px-4 text-sm transition disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-cyan-400/40';

export const View: React.FC = () => {
  const { t } = useScopedI18n('core_apps/templates');
  const handle = useTemplateLibrary();
  const { library, widgets, status } = handle;
  const [draft, setDraft] = useState<Draft | null>(null);
  const [selected, setSelected] = useState('');

  useEffect(() => {
    if (!library || !selected) return;
    const found = library.custom.find((c) => c.id === selected);
    if (found) setDraft({ id: found.id, name: found.name, layout: found.layout, fresh: false });
  }, [library, selected]);

  const create = () => {
    setSelected('');
    setDraft({ id: '', name: '', layout: defaultLayout(), fresh: true });
  };
  const open = (id: string) => setSelected(id);
  const id = draft ? (draft.fresh ? slugify(draft.name) : draft.id) : '';
  const valid = draft !== null && draft.name.trim().length > 0 && SLUG.test(id);

  const save = async () => {
    if (!draft || !valid) return;
    if (await handle.save(id, draft.name.trim(), draft.layout)) {
      setSelected(id);
      setDraft({ ...draft, id, fresh: false });
    }
  };
  const remove = async () => {
    if (draft && !draft.fresh && (await handle.remove(draft.id))) {
      setDraft(null);
      setSelected('');
    }
  };

  return (
    <ModuleFrame icon={LayoutTemplate} title={t('title')} subtitle={t('templates_hint')}>
      <div className="grid gap-4 cq-xl:grid-cols-[16rem_1fr]">
        <Panel title={t('lib_custom')} action={<button type="button" onClick={create} className={`${button} bg-cyan-400 font-semibold text-slate-950`}>{t('lib_new')}</button>}>
          {!library && <p className="text-sm text-on-surface-variant">{t('loading')}</p>}
          <ul className="flex flex-col gap-1.5">
            {library?.custom.map((c) => (
              <li key={c.id}>
                <button
                  type="button"
                  aria-current={c.id === selected}
                  onClick={() => open(c.id)}
                  className={`min-h-[2.75rem] w-full rounded-xl border px-3 text-left text-sm focus-visible:ring-2 focus-visible:ring-cyan-400/40 ${c.id === selected ? 'border-cyan-400/70 bg-cyan-400/10 text-slate-100' : 'border-slate-700 text-slate-200'}`}
                >
                  {c.name}
                </button>
              </li>
            ))}
          </ul>
          {library && library.custom.length === 0 && <p className="text-sm text-on-surface-variant">{t('lib_empty')}</p>}
          <h4 className="mb-2 mt-5 text-xs font-semibold uppercase tracking-widest text-on-surface-variant">{t('lib_builtin')}</h4>
          <ul className="flex flex-col gap-1 text-sm text-slate-300">
            {library?.builtin.filter((b) => b !== 'personale').map((b) => (
              <li key={b}>{t(`tpl_${b}`)}</li>
            ))}
          </ul>
        </Panel>
        <Panel title={draft ? (draft.fresh ? t('lib_new') : draft.name) : t('lib_editor')}>
          {!draft && <p className="text-sm text-on-surface-variant">{t('lib_pick')}</p>}
          {draft && (
            <div className="flex flex-col gap-4">
              <label className="flex flex-col gap-1 text-sm text-on-surface-variant">
                {t('lib_name')}
                <input
                  value={draft.name}
                  maxLength={40}
                  onChange={(e) => setDraft({ ...draft, name: e.target.value })}
                  className="min-h-[2.75rem] rounded-xl border border-slate-700 bg-slate-950/70 px-3 text-sm text-slate-100 focus-visible:ring-2 focus-visible:ring-cyan-400/40"
                />
              </label>
              <LayoutEditor layout={draft.layout} widgets={widgets} onChange={(layout) => setDraft({ ...draft, layout })} t={t} />
              <div className="flex flex-wrap items-center gap-2">
                <button type="button" disabled={!valid || status === 'saving'} onClick={save} className={`${button} bg-cyan-400 font-semibold text-slate-950`}>
                  {t('lib_save')}
                </button>
                {!draft.fresh && (
                  <button type="button" onClick={remove} className={`${button} border border-slate-700 text-slate-200`}>
                    {t('lib_delete')}
                  </button>
                )}
                <span role="status" aria-live="polite" className="text-xs text-on-surface-variant">
                  {status === 'saved' ? t('templates_saved') : status === 'failed' ? t('templates_failed') : ''}
                </span>
              </div>
            </div>
          )}
        </Panel>
      </div>
    </ModuleFrame>
  );
};

export default View;
