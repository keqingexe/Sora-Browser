import React from 'react';
import { Reorder } from 'framer-motion';
import {
  Copy,
  Minus,
  Plus,
  Square,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { WeaselLogo } from './WeaselLogo';
import { SiteFavicon } from './SiteFavicon';
import type { BrowserTab, WindowState } from '../types/browser';

interface TopTabBarProps {
  tabs: BrowserTab[];
  activeTabId: string;
  windowState: WindowState;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onNewTab: () => void;
  onToggleMuteTab: (tabId: string) => void;
  onReorderTabs: (reordered: BrowserTab[]) => void;
  onStartDrag: () => void;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
}

export const TopTabBar: React.FC<TopTabBarProps> = ({
  tabs,
  activeTabId,
  windowState,
  onSelectTab,
  onCloseTab,
  onNewTab,
  onToggleMuteTab,
  onReorderTabs,
  onStartDrag,
  onMinimize,
  onToggleMaximize,
  onClose,
}) => {
  return (
    <div
      onMouseDown={(e) => {
        if (e.button !== 0) return;
        if ((e.target as HTMLElement).closest('.weasel-no-drag')) return;
        onStartDrag();
      }}
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest('.weasel-no-drag')) return;
        onToggleMaximize();
      }}
      className="weasel-drag-region relative z-30 flex h-[44px] w-full shrink-0 items-center bg-[var(--v-bg)] px-2"
    >
      {/* Far Left: Theme-Aware Weasel Icon */}
      <div className="weasel-no-drag mr-1.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg">
        <WeaselLogo size={22} />
      </div>

      {/* Center: Floating Pill Tabs */}
      <div className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
        <Reorder.Group
          axis="x"
          values={tabs}
          onReorder={onReorderTabs}
          className="flex items-center gap-1"
        >
          {tabs.map((tab) => {
            const isActive = tab.id === activeTabId;
            return (
              <Reorder.Item
                key={tab.id}
                value={tab}
                className="weasel-no-drag list-none shrink-0"
              >
                <div
                  onClick={() => onSelectTab(tab.id)}
                  title={tab.title}
                  className={`group relative my-1.5 flex h-[32px] w-[196px] max-w-[220px] cursor-pointer items-center gap-2 overflow-hidden rounded-lg px-3 transition-colors ${
                    isActive
                      ? 'bg-[var(--v-surface)] text-[var(--v-text)] font-medium shadow-sm'
                      : 'bg-transparent text-[var(--v-muted)] hover:bg-white/[0.06] hover:text-[var(--v-text)]'
                  }`}
                >
                  {/* 2px Accent Top Line on Active Tab */}
                  {isActive && (
                    <span className="pointer-events-none absolute top-0 left-0 right-0 h-[2px] weasel-accent-gradient" />
                  )}

                  <SiteFavicon
                    url={tab.url}
                    title={tab.title}
                    faviconUrl={tab.favicon}
                    size={16}
                    sparkleClassName={isActive ? 'text-[var(--v-accent-solid)]' : 'text-[var(--v-muted)]'}
                    fallbackClassName="text-[10px]"
                  />

                  <span className="min-w-0 flex-1 truncate text-[13px]">{tab.title}</span>

                  {/* Audible Brass Indicator */}
                  {tab.isAudible && (
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onToggleMuteTab(tab.id);
                      }}
                      title={tab.isMuted ? 'Sesi Aç' : 'Sekmeyi Sustur'}
                      className="flex h-5 w-5 shrink-0 items-center justify-center rounded hover:bg-white/[0.09]"
                    >
                      {tab.isMuted ? (
                        <VolumeX className="h-3.5 w-3.5 text-[var(--v-muted)]" />
                      ) : (
                        <Volume2 className="h-3.5 w-3.5 text-[var(--v-accent-solid)]" />
                      )}
                    </button>
                  )}

                  {/* Close Tab Button */}
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onCloseTab(tab.id);
                    }}
                    title="Sekmeyi Kapat"
                    className={`flex h-5 w-5 shrink-0 items-center justify-center rounded transition-colors ${
                      isActive
                        ? 'text-[var(--v-muted)] hover:bg-white/[0.09] hover:text-[var(--v-text)]'
                        : 'text-[var(--v-muted)] opacity-0 group-hover:opacity-100 hover:bg-white/[0.09] hover:text-[var(--v-text)]'
                    }`}
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>
              </Reorder.Item>
            );
          })}
        </Reorder.Group>

        {/* New Tab (+) Button */}
        <button
          type="button"
          onClick={onNewTab}
          title="Yeni Sekme (Ctrl+T)"
          className="weasel-no-drag ml-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.06] hover:text-[var(--v-text)]"
        >
          <Plus className="h-4 w-4" />
        </button>
      </div>

      {/* Far Right: OS Window Controls */}
      <div className="weasel-no-drag ml-2 flex shrink-0 items-center gap-0.5">
        <button
          onClick={onMinimize}
          aria-label="Küçült"
          className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.06] hover:text-[var(--v-text)]"
        >
          <Minus className="h-4 w-4" />
        </button>

        <button
          onClick={onToggleMaximize}
          aria-label={windowState.isMaximized ? 'Önceki Boyut' : 'Ekranı Kapla'}
          className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.06] hover:text-[var(--v-text)]"
        >
          {windowState.isMaximized ? (
            <Copy className="h-3.5 w-3.5" />
          ) : (
            <Square className="h-3.5 w-3.5" />
          )}
        </button>

        <button
          onClick={onClose}
          aria-label="Kapat"
          className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-red-500/80 hover:text-white"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
};
