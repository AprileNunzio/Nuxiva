import React from 'react';
import { Check, UserRound } from 'lucide-react';
import { useScopedI18n } from '../../../shared/i18n/useScopedI18n';
import { HOUSEHOLD_SLUG } from '../api';
import { SaveState, useSportPerson } from './PersonContext';

const STATE_KEYS: Readonly<Record<SaveState, string>> = {
  idle: '',
  saving: 'person_saving',
  saved: 'person_saved',
  error: 'person_save_error',
};

export const PersonPicker: React.FC = () => {
  const { t } = useScopedI18n('apps/sport');
  const { people, slug, setSlug, saveState, ready } = useSportPerson();
  const stateKey = STATE_KEYS[saveState];

  return (
    <div className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200 bg-white/90 px-3 py-2">
      <UserRound className="h-4 w-4 shrink-0 text-cyan-600" aria-hidden="true" />
      <label htmlFor="sport-person" className="text-xs font-semibold text-slate-600">
        {t('person_label')}
      </label>
      <select
        id="sport-person"
        value={slug}
        disabled={!ready}
        onChange={(event) => setSlug(event.target.value)}
        className="min-w-0 flex-1 rounded-xl border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs font-semibold text-slate-900 focus:border-cyan-500 focus:outline-none sm:max-w-xs sm:flex-none"
      >
        {(people.length ? people : [{ slug: HOUSEHOLD_SLUG, name: '', role: 'household' }]).map((person) => (
          <option key={person.slug} value={person.slug}>
            {person.slug === HOUSEHOLD_SLUG ? t('person_household') : person.name}
          </option>
        ))}
      </select>
      {stateKey && (
        <span
          role="status"
          className={`flex items-center gap-1 text-[11px] font-semibold ${saveState === 'error' ? 'text-rose-600' : 'text-emerald-700'}`}
        >
          {saveState === 'saved' && <Check className="h-3.5 w-3.5" aria-hidden="true" />}
          {t(stateKey)}
        </span>
      )}
    </div>
  );
};
