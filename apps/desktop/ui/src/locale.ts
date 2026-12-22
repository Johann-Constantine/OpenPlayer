import { createContext, useContext } from 'react';
import { translations } from './languages';

export const Language = createContext('en');
export function useText(extra?: Record<string, [string, string]>) {
  const language = useContext(Language);
  return textFor(language, extra);
}
export function textFor(language: string, extra?: Record<string, [string, string]>) {
  return (key: string) => {
    if (language === 'en') return key;
    const index = language === 'tr' ? 0 : 1;
    const pair = extra?.[key] ?? translations[key];
    return Array.isArray(pair) ? pair[index] : key;
  };
}
