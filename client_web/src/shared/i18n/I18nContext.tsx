import React, { createContext, useContext, useState, useEffect } from 'react';
import { SupportedLanguage, TRANSLATIONS, TranslationKey } from './translations';
import { availableLanguages } from './languageRegistry';
import { dictionaryFor, directionOf, resolveLanguage } from './resolveLanguage';

interface I18nContextType {
  lang: SupportedLanguage;
  setLang: (lang: SupportedLanguage) => void;
  t: (key: TranslationKey) => string;
}

const I18nContext = createContext<I18nContextType | null>(null);

export const I18nProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [lang, setLangState] = useState<SupportedLanguage>(() =>
    resolveLanguage([localStorage.getItem('nuxiva_ui_lang'), ...navigator.languages, navigator.language], availableLanguages));

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = directionOf(lang);
  }, [lang]);

  const setLang = (newLang: SupportedLanguage) => {
    setLangState(newLang);
    localStorage.setItem('nuxiva_ui_lang', newLang);
  };

  const t = (key: TranslationKey): string => {
    const dict = dictionaryFor<Record<string, string>>(TRANSLATIONS, lang);
    return dict?.[key] || TRANSLATIONS.en[key] || key;
  };

  return (
    <I18nContext.Provider value={{ lang, setLang, t }}>
      {children}
    </I18nContext.Provider>
  );
};

export const useI18n = (): I18nContextType => {
  const ctx = useContext(I18nContext);
  if (!ctx) {
    throw new Error('useI18n must be used within an I18nProvider');
  }
  return ctx;
};

/** Nested provider: a window locale never changes the desktop preference. */
export const ScopedI18nProvider: React.FC<{
  lang: SupportedLanguage;
  onChange: (lang: SupportedLanguage) => void;
  children: React.ReactNode;
}> = ({ lang, onChange, children }) => (
  <I18nContext.Provider value={{ lang, setLang: onChange, t: (key) => dictionaryFor<Record<string, string>>(TRANSLATIONS, lang)?.[key] || TRANSLATIONS.en[key] || key }}>
    {children}
  </I18nContext.Provider>
);
