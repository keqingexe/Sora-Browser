import { useCallback, useEffect, useState } from 'react';
import type { HistoryEntry } from '../types/browser';

const STORAGE_KEY = 'vellum.history.v1';
const MAX_HISTORY_ENTRIES = 250;

function loadHistory(): HistoryEntry[] {
  if (typeof window === 'undefined') return [];
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(
      (item): item is HistoryEntry =>
        Boolean(item) &&
        typeof item.id === 'string' &&
        typeof item.queryOrUrl === 'string' &&
        (item.type === 'search' || item.type === 'url')
    );
  } catch {
    return [];
  }
}

export function useSearchHistory() {
  const [history, setHistory] = useState<HistoryEntry[]>(loadHistory);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(history));
    } catch {
      // Ignore storage quota errors
    }
  }, [history]);

  const addHistoryEntry = useCallback(
    (queryOrUrl: string, title: string, type: 'search' | 'url') => {
      const cleaned = queryOrUrl.trim();
      if (!cleaned) return;
      const now = Date.now();
      const entry: HistoryEntry = {
        id: `hist-${now}-${Math.random().toString(36).slice(2, 7)}`,
        queryOrUrl: cleaned,
        title: title.trim() || cleaned,
        type,
        timestamp: now,
      };
      setHistory((prev) => {
        const latest = prev[0];
        if (
          latest &&
          latest.type === type &&
          latest.queryOrUrl.toLowerCase() === cleaned.toLowerCase()
        ) {
          const updatedLatest: HistoryEntry = {
            ...latest,
            title: title.trim() || latest.title,
            timestamp: now,
          };
          return [updatedLatest, ...prev.slice(1)];
        }
        const deduped = prev.filter(
          (item) => !(item.type === type && item.queryOrUrl.toLowerCase() === cleaned.toLowerCase())
        );
        return [entry, ...deduped].slice(0, MAX_HISTORY_ENTRIES);
      });
    },
    []
  );

  const removeHistoryEntry = useCallback((id: string) => {
    setHistory((prev) => prev.filter((item) => item.id !== id));
  }, []);

  const clearHistory = useCallback(() => {
    setHistory([]);
  }, []);

  return {
    history,
    addHistoryEntry,
    removeHistoryEntry,
    clearHistory,
  };
}
