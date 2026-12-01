import type { BookmarkItem, BrowserTab } from '../types/browser';

export const INITIAL_TABS: BrowserTab[] = [
  {
    id: 'tab-welcome',
    workspace: 'genel',
    title: 'Yeni Sekme',
    url: 'vesper://newtab',
    pinned: false,
    lifecycle: 'active',
    estimatedRamMb: 64,
    isLoading: false,
    loadProgress: 100,
    isSecure: true,
    history: ['vesper://newtab'],
    historyIndex: 0,
  },
];

export const INITIAL_BOOKMARKS: BookmarkItem[] = [
  {
    id: 'bm-1',
    title: 'Vellum Browser Mimari',
    url: 'vesper://architecture',
    folder: 'Koleksiyon',
    addedAt: 'Bugün',
  },
  {
    id: 'bm-2',
    title: 'Chrome Eklentileri (MV3)',
    url: 'vesper://extensions',
    folder: 'Koleksiyon',
    addedAt: 'Bugün',
  },
  {
    id: 'bm-3',
    title: 'GitHub',
    url: 'https://github.com',
    folder: 'Geliştirme',
    addedAt: 'Dün',
  },
  {
    id: 'bm-4',
    title: 'MDN Web Docs',
    url: 'https://developer.mozilla.org',
    folder: 'Geliştirme',
    addedAt: 'Dün',
  },
];
