import React from 'react';
import { Reorder } from 'framer-motion';
import {
  Copy,
  Globe,
  Minus,
  Plus,
  Sparkles,
  Square,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { VesperLogo } from './VesperLogo';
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

const TabFavicon: React.FC<{ url: string; isActive: boolean }> = ({ url, isActive }) => {
  const [failed, setFailed] = React.useState(false);

  if (url.startsWith('vesper://')) {
    return (
      <Sparkles
        className={`h-4 w-4 shrink-0 ${isActive ? 'text-[#C5A059]' : 'text-[#9E9791]'}`}
      />
    );
  }

  let hostname = '';
  try {
    hostname = new URL(url).hostname;
  } catch {
    hostname = '';
  }

  if (!hostname || failed) {
    return (
      <Globe
        className={`h-4 w-4 shrink-0 ${isActive ? 'text-[#F2EFE9]' : 'text-[#9E9791]'}`}
      />
    );
  }

  return (
    <img
      src={`https://www.google.com/s2/favicons?domain=${encodeURIComponent(hostname)}&sz=32`}
      alt=""
      width={16}
      height={16}
      onError={() => setFailed(true)}
      className="h-4 w-4 shrink-0 rounded-sm object-contain"
    />
  );
};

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
        if ((e.target as HTMLElement).closest('.vesper-no-drag')) return;
        onStartDrag();
      }}
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest('.vesper-no-drag')) return;
        onToggleMaximize();
      }}
      className="vesper-drag-region relative z-30 flex h-[44px] w-full shrink-0 items-center bg-[#141214] px-2"
    >
      {/* Far Left: Aged Brass Vesper Icon */}
      <div className="vesper-no-drag mr-1.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg">
        <VesperLogo size={22} />
      </div>

      {/* Center: Floating Firefox Proton Pill Tabs */}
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
                className="vesper-no-drag list-none shrink-0"
              >
                <div
                  onClick={() => onSelectTab(tab.id)}
                  title={tab.title}
                  className={`group relative my-1.5 flex h-[32px] w-[196px] max-w-[220px] cursor-pointer items-center gap-2 overflow-hidden rounded-lg px-3 transition-colors ${
                    isActive
                      ? 'bg-[#232024] text-[#F2EFE9] font-medium shadow-sm'
                      : 'bg-transparent text-[#9E9791] hover:bg-[#1E1B1F] hover:text-[#F2EFE9]'
                  }`}
                >
                  {/* 2px #C5A059 Top Brass Line on Active Tab */}
                  {isActive && (
                    <span className="pointer-events-none absolute top-0 left-0 right-0 h-[2px] bg-[#C5A059]" />
                  )}

                  <TabFavicon url={tab.url} isActive={isActive} />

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
                      className="flex h-5 w-5 shrink-0 items-center justify-center rounded hover:bg-[#2C282E]"
                    >
                      {tab.isMuted ? (
                        <VolumeX className="h-3.5 w-3.5 text-[#9E9791]" />
                      ) : (
                        <Volume2 className="h-3.5 w-3.5 text-[#C5A059]" />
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
                        ? 'text-[#9E9791] hover:bg-[#2C282E] hover:text-[#F2EFE9]'
                        : 'text-[#9E9791] opacity-0 group-hover:opacity-100 hover:bg-[#2C282E] hover:text-[#F2EFE9]'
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
          className="vesper-no-drag ml-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[#9E9791] transition-colors hover:bg-[#1E1B1F] hover:text-[#F2EFE9]"
        >
          <Plus className="h-4 w-4" />
        </button>
      </div>

      {/* Far Right: OS Window Controls */}
      <div className="vesper-no-drag ml-2 flex shrink-0 items-center gap-0.5">
        <button
          onClick={onMinimize}
          aria-label="Küçült"
          className="flex h-8 w-8 items-center justify-center rounded-lg text-[#9E9791] transition-colors hover:bg-[#1E1B1F] hover:text-[#F2EFE9]"
        >
          <Minus className="h-4 w-4" />
        </button>

        <button
          onClick={onToggleMaximize}
          aria-label={windowState.isMaximized ? 'Önceki Boyut' : 'Ekranı Kapla'}
          className="flex h-8 w-8 items-center justify-center rounded-lg text-[#9E9791] transition-colors hover:bg-[#1E1B1F] hover:text-[#F2EFE9]"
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
          className="flex h-8 w-8 items-center justify-center rounded-lg text-[#9E9791] transition-colors hover:bg-[#7A2035] hover:text-[#F2EFE9]"
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
};
