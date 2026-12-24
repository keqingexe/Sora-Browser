import React, { useEffect, useRef, useState } from 'react';
import { renderAsync } from 'docx-preview';
import { useViewerNavigation } from '../hooks/useViewerNavigation';
import {
  Download,
  FileText,
  FolderOpen,
  Moon,
  Printer,
  Search,
  Sun,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';

interface WeaselDocxViewerProps {
  sourceUrl: string;
  onOpenOtherDoc?: (nextUrl: string) => void;
}

function extractFilename(url: string): string {
  try {
    const clean = url.split('?')[0].split('#')[0];
    const seg = decodeURIComponent(clean.split('/').pop() || 'document.docx');
    return seg || 'document.docx';
  } catch {
    return 'document.docx';
  }
}

export const WeaselDocxViewer: React.FC<WeaselDocxViewerProps> = ({
  sourceUrl,
  onOpenOtherDoc,
}) => {
  const [scale, setScale] = useState<number>(1.0);
  const [pageCount, setPageCount] = useState<number>(0);
  const [nightMode, setNightMode] = useState<boolean>(false);
  const [searchOpen, setSearchOpen] = useState<boolean>(false);
  const [searchQuery, setSearchQuery] = useState<string>('');
  const [loading, setLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);
  const [sandboxHtml, setSandboxHtml] = useState<string>('');
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const fileName = extractFilename(sourceUrl);
  const apiUrl = `/api/pdf?src=${encodeURIComponent(sourceUrl)}`;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setPageCount(0);
    setSandboxHtml('');

    const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
    fetch(apiUrl, { cache: 'no-store', headers: { 'X-Weasel-Token': token } })
      .then(async (res) => {
        if (!res.ok) {
          throw new Error(`Dosya okunamadı (${res.status})`);
        }
        return await res.blob();
      })
      .then(async (blob) => {
        if (cancelled) return;
        const detachedDoc = document.implementation.createHTMLDocument('weasel-docx');
        const container = detachedDoc.createElement('div');
        detachedDoc.body.appendChild(container);
        await renderAsync(blob, container, undefined, {
          className: 'weasel-docx',
          inWrapper: true,
          ignoreWidth: false,
          ignoreHeight: false,
          ignoreFonts: false,
          breakPages: true,
          ignoreLastRenderedPageBreak: false,
          experimental: true,
          trimXmlDeclaration: true,
          useBase64URL: true,
          renderHeaders: true,
          renderFooters: true,
          renderFootnotes: true,
          renderEndnotes: true,
        });
        if (cancelled) return;
        // Strip any active tags or inline event handlers before embedding in sandbox="" iframe
        container.querySelectorAll('script,iframe,object,embed,base,meta').forEach((el) => el.remove());
        container.querySelectorAll('*').forEach((el) => {
          for (const attr of Array.from(el.attributes)) {
            const name = attr.name.toLowerCase();
            const val = attr.value.trim().toLowerCase();
            if (name.startsWith('on') || val.startsWith('javascript:') || val.startsWith('vbscript:')) {
              el.removeAttribute(attr.name);
            }
          }
        });
        const pages = container.querySelectorAll('section.weasel-docx');
        setPageCount(pages.length || 1);
        const docHtml = `<!DOCTYPE html><html><head><meta charset="utf-8"><style>
          body { margin: 0; padding: 24px 16px; background: #0d1018; }
          .weasel-docx-wrapper { background: transparent !important; padding: 0 !important; display: flex !important; flex-direction: column !important; align-items: center !important; gap: 24px !important; }
          .weasel-docx-wrapper > section.weasel-docx { background: #ffffff !important; color: #111827 !important; box-shadow: 0 18px 48px rgba(0, 0, 0, 0.55) !important; border-radius: 6px !important; margin-bottom: 0 !important; user-select: text !important; }
        </style></head><body>${container.innerHTML}</body></html>`;
        setSandboxHtml(docHtml);
        setLoading(false);
      })
      .catch((err) => {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : 'DOCX belgesi açılamadı.');
        setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [apiUrl]);

  useViewerNavigation({
    viewportRef,
    active: !loading && !error,
  });

  // Ctrl+/Ctrl-/Ctrl+0 zoom, Ctrl+Wheel zoom, Ctrl+F search
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const ctrl = e.ctrlKey || e.metaKey;
      if (ctrl && (e.key === '+' || e.key === '=' || e.code === 'NumpadAdd')) {
        e.preventDefault();
        setScale((s) => Math.min(3.0, Number((s + 0.1).toFixed(2))));
      } else if (ctrl && (e.key === '-' || e.key === '_' || e.code === 'NumpadSubtract')) {
        e.preventDefault();
        setScale((s) => Math.max(0.5, Number((s - 0.1).toFixed(2))));
      } else if (ctrl && (e.key === '0' || e.code === 'Numpad0')) {
        e.preventDefault();
        setScale(1.0);
      } else if (ctrl && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        setSearchOpen(true);
        window.setTimeout(() => searchInputRef.current?.focus(), 30);
      } else if (e.key === 'Escape' && searchOpen) {
        setSearchOpen(false);
      }
    };
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        setScale((s) =>
          e.deltaY < 0
            ? Math.min(3.0, Number((s + 0.1).toFixed(2)))
            : Math.max(0.5, Number((s - 0.1).toFixed(2)))
        );
      }
    };
    window.addEventListener('keydown', onKeyDown);
    const vp = viewportRef.current;
    vp?.addEventListener('wheel', onWheel, { passive: false });
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      vp?.removeEventListener('wheel', onWheel);
    };
  }, [searchOpen]);

  const handleFindNext = () => {
    const q = searchQuery.trim();
    if (!q) return;
    (window as unknown as { find?: (s: string) => boolean }).find?.(q);
  };

  const handleOpenFile = async () => {
    try {
      const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
      const res = await fetch('/api/pdf/pick', { cache: 'no-store', headers: { 'X-Weasel-Token': token } });
      const data = await res.json();
      if (data?.ok && data.url && onOpenOtherDoc) {
        onOpenOtherDoc(data.url);
      }
    } catch {
      // ignore
    }
  };

  const handleDownload = () => {
    const a = document.createElement('a');
    a.href = apiUrl;
    a.download = fileName.toLowerCase().endsWith('.docx') ? fileName : `${fileName}.docx`;
    document.body.appendChild(a);
    a.click();
    a.remove();
  };

  return (
    <div className="flex h-full w-full flex-col bg-[var(--v-bg)] text-[var(--v-text)]">
      {/* Modern Weasel DOCX Toolbar */}
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-white/10 bg-[var(--v-surface)] px-4 py-2">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-[#2563EB] text-white shadow-sm">
            <FileText className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div className="max-w-[220px] truncate text-xs font-semibold text-[var(--v-text)]" title={fileName}>
              {fileName}
            </div>
            <div className="text-[10.5px] text-[var(--v-muted)]">
              Weasel DOCX Okuyucu {pageCount > 0 ? `· ${pageCount} sayfa` : '· Word Belgesi'}
            </div>
          </div>
        </div>

        {/* Zoom & Reading Controls */}
        <div className="flex items-center gap-1.5">
          <div className="flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-1.5 py-1">
            <button
              type="button"
              onClick={() => setScale((s) => Math.max(0.5, Number((s - 0.1).toFixed(2))))}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              title="Uzaklaştır (Ctrl -)"
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => setScale(1.0)}
              className="px-1.5 font-mono text-[11px] text-[var(--v-text)] hover:text-[var(--v-accent-to)]"
              title="Varsayılan Yakınlaştırma (Ctrl 0)"
            >
              {Math.round(scale * 100)}%
            </button>
            <button
              type="button"
              onClick={() => setScale((s) => Math.min(3.0, Number((s + 0.1).toFixed(2))))}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              title="Yakınlaştır (Ctrl +)"
            >
              <ZoomIn className="h-3.5 w-3.5" />
            </button>
          </div>

          <button
            type="button"
            onClick={() => setNightMode((v) => !v)}
            className={`flex h-8 w-8 items-center justify-center rounded-xl border transition-colors ${
              nightMode
                ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]'
            }`}
            title="Gece Okuma Modu"
          >
            {nightMode ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
          </button>

          <button
            type="button"
            onClick={() => {
              setSearchOpen((v) => !v);
              window.setTimeout(() => searchInputRef.current?.focus(), 30);
            }}
            className={`flex h-8 w-8 items-center justify-center rounded-xl border transition-colors ${
              searchOpen
                ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]'
            }`}
            title="Belgede Ara (Ctrl+F)"
          >
            <Search className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Right File Actions */}
        <div className="flex items-center gap-1.5">
          {onOpenOtherDoc && (
            <button
              type="button"
              onClick={handleOpenFile}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-2.5 py-1.5 text-xs font-medium text-[var(--v-text)] hover:border-[var(--v-accent-border)] hover:bg-white/[0.1]"
            >
              <FolderOpen className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
              <span>Dosya Aç</span>
            </button>
          )}
          <button
            type="button"
            onClick={handleDownload}
            className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-2.5 py-1.5 text-xs font-medium text-[var(--v-text)] hover:bg-white/[0.1]"
            title="İndir"
          >
            <Download className="h-3.5 w-3.5" />
            <span>İndir</span>
          </button>
          <button
            type="button"
            onClick={() => window.print()}
            className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/10 bg-white/[0.05] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
            title="Yazdır"
          >
            <Printer className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {searchOpen && (
        <div className="flex shrink-0 items-center justify-between gap-2 border-b border-white/10 bg-[var(--v-surface)]/95 px-4 py-2">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              handleFindNext();
            }}
            className="flex flex-1 items-center gap-2"
          >
            <Search className="h-3.5 w-3.5 text-[var(--v-muted)]" />
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Belge içinde ara ve Enter'a bas..."
              className="w-full max-w-sm rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1 text-xs text-[var(--v-text)] outline-none focus:border-[var(--v-accent-solid)]"
            />
            <button type="submit" className="weasel-accent-gradient rounded-lg px-3 py-1 text-xs font-semibold">
              Bul
            </button>
          </form>
          <button
            type="button"
            onClick={() => setSearchOpen(false)}
            className="flex h-6 w-6 items-center justify-center rounded-md hover:bg-white/10"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Multi-Page Faithful Word Viewport */}
      <div
        ref={viewportRef}
        tabIndex={0}
        onClick={() => viewportRef.current?.focus()}
        className="flex-1 overflow-auto bg-[#0d1018] px-4 py-6 outline-none"
      >
        <style>{`
          .weasel-docx-wrapper {
            background: transparent !important;
            padding: 0 !important;
            display: flex !important;
            flex-direction: column !important;
            align-items: center !important;
            gap: 24px !important;
          }
          .weasel-docx-wrapper > section.weasel-docx {
            background: #ffffff !important;
            color: #111827 !important;
            box-shadow: 0 18px 48px rgba(0, 0, 0, 0.55) !important;
            border-radius: 6px !important;
            margin-bottom: 0 !important;
            user-select: text !important;
          }
        `}</style>

        {loading && (
          <div className="flex h-40 items-center justify-center text-sm text-[var(--v-muted)]">
            Belge yükleniyor...
          </div>
        )}
        {error && (
          <div className="mx-auto mt-16 max-w-md rounded-2xl border border-rose-500/30 bg-rose-500/10 p-5 text-center">
            <div className="text-sm font-semibold text-rose-200">Belge Açılamadı</div>
            <div className="mt-1.5 text-xs text-rose-200/80">{error}</div>
          </div>
        )}
        {!loading && !error && sandboxHtml && (
          <iframe
            title={fileName}
            sandbox=""
            srcDoc={sandboxHtml}
            style={{
              transform: scale !== 1 ? `scale(${scale})` : undefined,
              transformOrigin: 'top center',
              filter: nightMode ? 'invert(0.88) hue-rotate(180deg)' : undefined,
            }}
            className="h-full min-h-[82vh] w-full border-0 bg-[#0d1018]"
          />
        )}
      </div>
    </div>
  );
};
