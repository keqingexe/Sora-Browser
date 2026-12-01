import { useCallback, useEffect, useMemo, useState } from 'react';
import type { TopSiteItem } from '../types/browser';

const STORAGE_KEY = 'vesper.topSites.v1';

const DEFAULT_TOP_SITES: TopSiteItem[] = [
  {
    id: 'site-github',
    url: 'https://github.com',
    hostname: 'github.com',
    title: 'GitHub',
    visitCount: 12,
    lastVisitedAt: Date.now() - 1000 * 60 * 10,
    pinned: false,
  },
  {
    id: 'site-youtube',
    url: 'https://www.youtube.com',
    hostname: 'youtube.com',
    title: 'YouTube',
    visitCount: 10,
    lastVisitedAt: Date.now() - 1000 * 60 * 25,
    pinned: false,
  },
  {
    id: 'site-wikipedia',
    url: 'https://www.wikipedia.org',
    hostname: 'wikipedia.org',
    title: 'Wikipedia',
    visitCount: 8,
    lastVisitedAt: Date.now() - 1000 * 60 * 60,
    pinned: false,
  },
  {
    id: 'site-reddit',
    url: 'https://www.reddit.com',
    hostname: 'reddit.com',
    title: 'Reddit',
    visitCount: 7,
    lastVisitedAt: Date.now() - 1000 * 60 * 90,
    pinned: false,
  },
  {
    id: 'site-x',
    url: 'https://x.com',
    hostname: 'x.com',
    title: 'X',
    visitCount: 6,
    lastVisitedAt: Date.now() - 1000 * 60 * 120,
    pinned: false,
  },
  {
    id: 'site-chatgpt',
    url: 'https://chatgpt.com',
    hostname: 'chatgpt.com',
    title: 'ChatGPT',
    visitCount: 6,
    lastVisitedAt: Date.now() - 1000 * 60 * 150,
    pinned: false,
  },
  {
    id: 'site-mdn',
    url: 'https://developer.mozilla.org',
    hostname: 'developer.mozilla.org',
    title: 'MDN Docs',
    visitCount: 5,
    lastVisitedAt: Date.now() - 1000 * 60 * 200,
    pinned: false,
  },
  {
    id: 'site-hn',
    url: 'https://news.ycombinator.com',
    hostname: 'news.ycombinator.com',
    title: 'Hacker News',
    visitCount: 4,
    lastVisitedAt: Date.now() - 1000 * 60 * 240,
    pinned: false,
  },
];

function loadInitialSites(): TopSiteItem[] {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_TOP_SITES;
    const parsed = JSON.parse(raw) as TopSiteItem[];
    if (Array.isArray(parsed) && parsed.length > 0) {
      return parsed;
    }
  } catch {
    // Fallback to defaults if localStorage is unavailable
  }
  return DEFAULT_TOP_SITES;
}

function formatSiteTitle(hostname: string, fallbackTitle?: string): string {
  if (fallbackTitle && !fallbackTitle.includes('://') && fallbackTitle.length <= 24) {
    return fallbackTitle;
  }
  const clean = hostname.replace(/^www\./, '').split('.')[0] ?? hostname;
  return clean.charAt(0).toUpperCase() + clean.slice(1);
}

/**
 * Firefox-style dynamic Top Sites & visit frequency manager.
 * Persists visitCount + lastVisitedAt in localStorage (mirroring Rust `vesper-storage` history schema).
 */
export function useTopSites(maxVisible = 8) {
  const [sites, setSites] = useState<TopSiteItem[]>(loadInitialSites);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(sites));
    } catch {
      // Ignore quota errors
    }
  }, [sites]);

  const recordVisit = useCallback((url: string, title?: string) => {
    if (!url || url.startsWith('vesper://')) return;

    try {
      const parsed = new URL(url);
      if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return;

      const hostname = parsed.hostname.replace(/^www\./, '').toLowerCase();
      const originUrl = `${parsed.protocol}//${parsed.hostname}`;
      const displayTitle = formatSiteTitle(hostname, title);
      const now = Date.now();

      setSites((prev) => {
        const existing = prev.find((s) => s.hostname === hostname);
        if (existing) {
          return prev.map((s) =>
            s.hostname === hostname
              ? {
                  ...s,
                  url: parsed.pathname === '/' ? originUrl : url,
                  title: s.title || displayTitle,
                  visitCount: s.visitCount + 1,
                  lastVisitedAt: now,
                }
              : s
          );
        }

        const created: TopSiteItem = {
          id: `site-${hostname}-${now}`,
          url: parsed.pathname === '/' ? originUrl : url,
          hostname,
          title: displayTitle,
          visitCount: 1,
          lastVisitedAt: now,
          pinned: false,
        };
        return [created, ...prev];
      });
    } catch {
      // Ignore invalid URLs
    }
  }, []);

  const togglePinSite = useCallback((id: string) => {
    setSites((prev) =>
      prev.map((s) => (s.id === id ? { ...s, pinned: !s.pinned } : s))
    );
  }, []);

  const removeSite = useCallback((id: string) => {
    setSites((prev) => prev.filter((s) => s.id !== id));
  }, []);

  const topSites = useMemo(() => {
    return [...sites]
      .sort((a, b) => {
        if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
        if (b.visitCount !== a.visitCount) return b.visitCount - a.visitCount;
        return b.lastVisitedAt - a.lastVisitedAt;
      })
      .slice(0, maxVisible);
  }, [sites, maxVisible]);

  return {
    topSites,
    recordVisit,
    togglePinSite,
    removeSite,
  };
}
