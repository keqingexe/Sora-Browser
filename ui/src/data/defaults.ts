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

export const INITIAL_BOOKMARKS: BookmarkItem[] = [];
