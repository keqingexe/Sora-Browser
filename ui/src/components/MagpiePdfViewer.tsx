import React, { useCallback, useEffect, useRef, useState } from 'react';
import * as pdfjsLib from 'pdfjs-dist';
import pdfWorkerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import { useViewerNavigation } from '../hooks/useViewerNavigation';
import {
  ChevronLeft,
  ChevronRight,
  Download,
  FileText,
  FolderOpen,
  Maximize2,
  Moon,
  PanelLeft,
  Printer,
  RotateCw,
  Search,
  Sun,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';

pdfjsLib.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

interface MagpiePdfViewerProps {
  sourceUrl: string;
  onOpenOtherPdf?: (nextUrl: string) => void;
}

function extractFilename(url: string): string {
  try {
    const clean = url.split('?')[0].split('#')[0];
    const seg = decodeURIComponent(clean.split('/').pop() || 'document.pdf');
    return seg || 'document.pdf';
  } catch {
    return 'document.pdf';
  }
}

interface PdfPageItemProps {
  pdfDoc: pdfjsLib.PDFDocumentProxy;
  pageNum: number;
  scale: number;
  rotation: number;
  defaultWidth: number;
  defaultHeight: number;
  nightMode: boolean;
  isMatch: boolean;
  onVisible: (pageNum: number) => void;
  registerContainer: (pageNum: number, el: HTMLDivElement | null) => void;
}

const PdfPageItem: React.FC<PdfPageItemProps> = ({
  pdfDoc,
  pageNum,
  scale,
  rotation,
  defaultWidth,
  defaultHeight,
  nightMode,
  isMatch,
  onVisible,
  registerContainer,
}) => {
  const wrapperRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [inView, setInView] = useState(pageNum <= 3);
  const [pageSize, setPageSize] = useState<{ w: number; h: number }>({
    w: Math.floor(defaultWidth * scale),
    h: Math.floor(defaultHeight * scale),
  });

  useEffect(() => {
    const swapped = rotation === 90 || rotation === 270;
    const bw = swapped ? defaultHeight : defaultWidth;
    const bh = swapped ? defaultWidth : defaultHeight;
    setPageSize({
      w: Math.floor(bw * scale),
      h: Math.floor(bh * scale),
    });
  }, [defaultWidth, defaultHeight, scale, rotation]);

  useEffect(() => {
    const el = wrapperRef.current;
    registerContainer(pageNum, el);
    if (!el) return;

    const io = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            setInView(true);
            if (entry.intersectionRatio >= 0.35) {
              onVisible(pageNum);
            }
          }
        }
      },
      { rootMargin: '900px 0px 900px 0px', threshold: [0.01, 0.4] }
    );
    io.observe(el);
    return () => {
      io.disconnect();
      registerContainer(pageNum, null);
    };
  }, [pageNum, onVisible, registerContainer]);

  useEffect(() => {
    if (!inView) return;
    let cancelled = false;
    let activeTask: pdfjsLib.RenderTask | null = null;

    const renderPage = async () => {
      try {
        const page = await pdfDoc.getPage(pageNum);
        if (cancelled) return;
        const canvas = canvasRef.current;
        if (!canvas) return;
        const ctx = canvas.getContext('2d', { alpha: false });
        if (!ctx) return;

        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        const cssViewport = page.getViewport({ scale, rotation });
        const renderViewport = page.getViewport({ scale: scale * dpr, rotation });

        const cssW = Math.floor(cssViewport.width);
        const cssH = Math.floor(cssViewport.height);
        setPageSize({ w: cssW, h: cssH });

        canvas.width = Math.floor(renderViewport.width);
        canvas.height = Math.floor(renderViewport.height);
        canvas.style.width = `${cssW}px`;
        canvas.style.height = `${cssH}px`;

        ctx.fillStyle = '#ffffff';
        ctx.fillRect(0, 0, canvas.width, canvas.height);

        activeTask = page.render({
          canvasContext: ctx,
          viewport: renderViewport,
        });
        await activeTask.promise;
      } catch (err) {
        if (!cancelled && err && (err as { name?: string }).name !== 'RenderingCancelledException') {
          console.error(`[MAGPIE-PDF] Page ${pageNum} render error:`, err);
        }
      }
    };

    void renderPage();
    return () => {
      cancelled = true;
      if (activeTask) {
        try {
          activeTask.cancel();
        } catch {
          // ignore
        }
      }
    };
  }, [pdfDoc, pageNum, scale, rotation, inView]);

  return (
    <div
      ref={wrapperRef}
      style={{ width: `${pageSize.w}px`, minHeight: `${pageSize.h}px` }}
      className={`relative overflow-hidden rounded-lg bg-white shadow-[0_14px_40px_rgba(0,0,0,0.55)] transition-all ${
        isMatch ? 'ring-2 ring-[var(--v-accent-solid)]' : 'ring-1 ring-white/10'
      }`}
    >
      <canvas
        ref={canvasRef}
        style={nightMode ? { filter: 'invert(0.88) hue-rotate(180deg)' } : undefined}
        className="block"
      />
    </div>
  );
};

const PDF_DPI_RATIO = 96 / 72; // Match Chrome/Edge/Word 96 DPI CSS scale at 100%

export const MagpiePdfViewer: React.FC<MagpiePdfViewerProps> = ({
  sourceUrl,
  onOpenOtherPdf,
}) => {
  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [numPages, setNumPages] = useState(0);
  const [currentPage, setCurrentPage] = useState(1);
  const [pageInput, setPageInput] = useState('1');
  const [baseSize, setBaseSize] = useState<{ w: number; h: number }>({ w: 595, h: 842 });
  const [zoom, setZoom] = useState(1.0);
  const scale = zoom * PDF_DPI_RATIO;
  const [rotation, setRotation] = useState(0);
  const [nightMode, setNightMode] = useState(false);
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [matchedPages, setMatchedPages] = useState<number[]>([]);
  const [matchIndex, setMatchIndex] = useState(0);
  const [searching, setSearching] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const viewportRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const pageContainersRef = useRef<Map<number, HTMLDivElement>>(new Map());

  const fileName = extractFilename(sourceUrl);
  const apiUrl = `/api/pdf?src=${encodeURIComponent(sourceUrl)}`;

  useEffect(() => {
    setPageInput(String(currentPage));
  }, [currentPage]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setPdfDoc(null);
    setNumPages(0);
    setCurrentPage(1);
    setMatchedPages([]);

    let loadingTask: pdfjsLib.PDFDocumentLoadingTask | null = null;

    const token = (window as unknown as { __MAGPIE_IPC_TOKEN__?: string }).__MAGPIE_IPC_TOKEN__ || '';
    fetch(apiUrl, { cache: 'no-store', headers: { 'X-Magpie-Token': token } })
      .then(async (res) => {
        if (!res.ok) {
          throw new Error(`PDF okunamadı (${res.status})`);
        }
        return await res.arrayBuffer();
      })
      .then(async (buf) => {
        if (cancelled) return;
        loadingTask = pdfjsLib.getDocument({
          data: new Uint8Array(buf),
          cMapUrl: '/pdfjs/cmaps/',
          cMapPacked: true,
          standardFontDataUrl: '/pdfjs/standard_fonts/',
          useSystemFonts: true,
          isEvalSupported: false,
        });
        const doc = await loadingTask.promise;
        if (cancelled) return;
        try {
          const p1 = await doc.getPage(1);
          const vp = p1.getViewport({ scale: 1 });
          if (!cancelled) {
            setBaseSize({ w: vp.width || 595, h: vp.height || 842 });
          }
        } catch {
          // keep A4 default
        }
        if (cancelled) return;
        setPdfDoc(doc);
        setNumPages(doc.numPages);
        setLoading(false);
      })
      .catch((err) => {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : 'PDF yüklenemedi.');
        setLoading(false);
      });

    return () => {
      cancelled = true;
      if (loadingTask) {
        void loadingTask.destroy();
      }
    };
  }, [apiUrl]);

  const registerContainer = useCallback((pageNum: number, el: HTMLDivElement | null) => {
    if (el) pageContainersRef.current.set(pageNum, el);
    else pageContainersRef.current.delete(pageNum);
  }, []);

  const handlePageVisible = useCallback((pageNum: number) => {
    setCurrentPage(pageNum);
  }, []);

  const jumpToPage = useCallback(
    (page: number) => {
      const clamped = Math.max(1, Math.min(numPages || 1, page));
      setCurrentPage(clamped);
      const el = pageContainersRef.current.get(clamped);
      el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    },
    [numPages]
  );

  const fitToWidth = useCallback(() => {
    const el = viewportRef.current;
    if (!el) return;
    const avail = Math.max(320, el.clientWidth - 64);
    const swapped = rotation === 90 || rotation === 270;
    const bw = swapped ? baseSize.h : baseSize.w;
    const next = Math.max(0.25, Math.min(4.0, Number((avail / (bw * PDF_DPI_RATIO)).toFixed(2))));
    setZoom(next);
  }, [baseSize, rotation]);

  useViewerNavigation({
    viewportRef,
    active: !loading && !error,
    onPrevPage: useCallback(() => jumpToPage(currentPage - 1), [currentPage, jumpToPage]),
    onNextPage: useCallback(() => jumpToPage(currentPage + 1), [currentPage, jumpToPage]),
  });

  // Keyboard shortcuts: Ctrl+/Ctrl-/Ctrl+0 zoom, Ctrl+F search, Esc close search
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const ctrl = e.ctrlKey || e.metaKey;
      if (ctrl && (e.key === '+' || e.key === '=' || e.code === 'NumpadAdd')) {
        e.preventDefault();
        setZoom((z) => Math.min(4.0, Number((z + 0.15).toFixed(2))));
      } else if (ctrl && (e.key === '-' || e.key === '_' || e.code === 'NumpadSubtract')) {
        e.preventDefault();
        setZoom((z) => Math.max(0.25, Number((z - 0.15).toFixed(2))));
      } else if (ctrl && (e.key === '0' || e.code === 'Numpad0')) {
        e.preventDefault();
        setZoom(1.0);
      } else if (ctrl && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        setSearchOpen(true);
        window.setTimeout(() => searchInputRef.current?.focus(), 30);
      } else if (e.key === 'Escape' && searchOpen) {
        setSearchOpen(false);
        setMatchedPages([]);
      }
    };
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        setZoom((z) =>
          e.deltaY < 0
            ? Math.min(4.0, Number((z + 0.1).toFixed(2)))
            : Math.max(0.25, Number((z - 0.1).toFixed(2)))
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

  // Full-document PDF text search
  const runSearch = async (query: string) => {
    const q = query.trim().toLowerCase();
    if (!q || !pdfDoc) {
      setMatchedPages([]);
      setMatchIndex(0);
      return;
    }
    setSearching(true);
    const hits: number[] = [];
    for (let p = 1; p <= pdfDoc.numPages; p++) {
      try {
        const page = await pdfDoc.getPage(p);
        const tc = await page.getTextContent();
        const text = tc.items
          .map((it) => ('str' in it ? it.str : ''))
          .join(' ')
          .toLowerCase();
        if (text.includes(q)) {
          hits.push(p);
        }
      } catch {
        // ignore page text extraction error
      }
    }
    setMatchedPages(hits);
    setMatchIndex(0);
    setSearching(false);
    if (hits.length > 0) {
      jumpToPage(hits[0]);
    }
  };

  const handleOpenFile = async () => {
    try {
      const token = (window as unknown as { __MAGPIE_IPC_TOKEN__?: string }).__MAGPIE_IPC_TOKEN__ || '';
      const res = await fetch('/api/pdf/pick', { cache: 'no-store', headers: { 'X-Magpie-Token': token } });
      const data = await res.json();
      if (data?.ok && data.url && onOpenOtherPdf) {
        onOpenOtherPdf(data.url);
      }
    } catch {
      // ignore
    }
  };

  const handleDownload = () => {
    const a = document.createElement('a');
    a.href = apiUrl;
    a.download = fileName.toLowerCase().endsWith('.pdf') ? fileName : `${fileName}.pdf`;
    document.body.appendChild(a);
    a.click();
    a.remove();
  };

  return (
    <div className="flex h-full w-full flex-col bg-[var(--v-bg)] text-[var(--v-text)]">
      {/* Modern Magpie PDF Toolbar */}
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-white/10 bg-[var(--v-surface)] px-3.5 py-2">
        <div className="flex min-w-0 items-center gap-2">
          <button
            type="button"
            onClick={() => setSidebarOpen((v) => !v)}
            className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border transition-colors ${
              sidebarOpen
                ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]'
            }`}
            title="Sayfa Listesi"
          >
            <PanelLeft className="h-4 w-4" />
          </button>
          <span className="magpie-accent-gradient flex h-8 w-8 shrink-0 items-center justify-center rounded-xl shadow-sm">
            <FileText className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div className="max-w-[200px] truncate text-xs font-semibold text-[var(--v-text)]" title={fileName}>
              {fileName}
            </div>
            <div className="text-[10.5px] text-[var(--v-muted)]">
              Magpie PDF Okuyucu {numPages > 0 ? `· ${numPages} sayfa` : ''}
            </div>
          </div>
        </div>

        {/* Center Page & Zoom Controls */}
        <div className="flex items-center gap-1.5">
          <div className="flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-1.5 py-1">
            <button
              type="button"
              onClick={() => jumpToPage(currentPage - 1)}
              disabled={currentPage <= 1}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)] disabled:opacity-35"
              title="Önceki Sayfa"
            >
              <ChevronLeft className="h-3.5 w-3.5" />
            </button>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                const parsed = parseInt(pageInput, 10);
                if (!Number.isNaN(parsed)) jumpToPage(parsed);
              }}
              className="flex items-center gap-1"
            >
              <input
                type="text"
                value={pageInput}
                onChange={(e) => setPageInput(e.target.value)}
                className="w-10 rounded-md border border-white/10 bg-black/25 px-1 py-0.5 text-center font-mono text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-solid)]"
              />
              <span className="pr-1 font-mono text-[11px] text-[var(--v-muted)]">
                / {numPages || '—'}
              </span>
            </form>
            <button
              type="button"
              onClick={() => jumpToPage(currentPage + 1)}
              disabled={currentPage >= numPages}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)] disabled:opacity-35"
              title="Sonraki Sayfa"
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-1.5 py-1">
            <button
              type="button"
              onClick={() => setZoom((z) => Math.max(0.25, Number((z - 0.15).toFixed(2))))}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              title="Uzaklaştır (Ctrl -)"
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => setZoom(1.0)}
              className="px-1.5 font-mono text-[11px] text-[var(--v-text)] hover:text-[var(--v-accent-to)]"
              title="Varsayılan Yakınlaştırma (Ctrl 0)"
            >
              {Math.round(zoom * 100)}%
            </button>
            <button
              type="button"
              onClick={() => setZoom((z) => Math.min(4.0, Number((z + 0.15).toFixed(2))))}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              title="Yakınlaştır (Ctrl +)"
            >
              <ZoomIn className="h-3.5 w-3.5" />
            </button>
          </div>

          <button
            type="button"
            onClick={fitToWidth}
            className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
            title="Genişliğe Sığdır"
          >
            <Maximize2 className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            onClick={() => setRotation((r) => (r + 90) % 360)}
            className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
            title="90° Döndür"
          >
            <RotateCw className="h-3.5 w-3.5" />
          </button>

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
          {onOpenOtherPdf && (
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

      {/* Inline Search Bar (Ctrl+F) */}
      {searchOpen && (
        <div className="flex shrink-0 items-center justify-between gap-2 border-b border-white/10 bg-[var(--v-surface)]/95 px-4 py-2">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void runSearch(searchQuery);
            }}
            className="flex flex-1 items-center gap-2"
          >
            <Search className="h-3.5 w-3.5 text-[var(--v-muted)]" />
            <input
              ref={searchInputRef}
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="PDF içinde ara ve Enter'a bas..."
              className="w-full max-w-sm rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1 text-xs text-[var(--v-text)] outline-none focus:border-[var(--v-accent-solid)]"
            />
            <button
              type="submit"
              className="magpie-accent-gradient rounded-lg px-3 py-1 text-xs font-semibold"
            >
              {searching ? 'Aranıyor...' : 'Ara'}
            </button>
          </form>
          <div className="flex items-center gap-1.5 text-xs text-[var(--v-muted)]">
            {matchedPages.length > 0 && (
              <>
                <span className="font-mono">
                  {matchIndex + 1} / {matchedPages.length} sayfa
                </span>
                <button
                  type="button"
                  onClick={() => {
                    const prev = (matchIndex - 1 + matchedPages.length) % matchedPages.length;
                    setMatchIndex(prev);
                    jumpToPage(matchedPages[prev]);
                  }}
                  className="flex h-6 w-6 items-center justify-center rounded-md bg-white/[0.06] hover:bg-white/15"
                >
                  <ChevronLeft className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => {
                    const next = (matchIndex + 1) % matchedPages.length;
                    setMatchIndex(next);
                    jumpToPage(matchedPages[next]);
                  }}
                  className="flex h-6 w-6 items-center justify-center rounded-md bg-white/[0.06] hover:bg-white/15"
                >
                  <ChevronRight className="h-3.5 w-3.5" />
                </button>
              </>
            )}
            <button
              type="button"
              onClick={() => {
                setSearchOpen(false);
                setMatchedPages([]);
              }}
              className="flex h-6 w-6 items-center justify-center rounded-md hover:bg-white/10"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Body: Optional Page Sidebar + Canvas Viewport */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {sidebarOpen && numPages > 0 && (
          <div className="w-44 shrink-0 overflow-y-auto border-r border-white/10 bg-[var(--v-surface)] p-2 space-y-1">
            {Array.from({ length: numPages }, (_, i) => i + 1).map((p) => (
              <button
                key={p}
                type="button"
                onClick={() => jumpToPage(p)}
                className={`flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-xs transition-colors ${
                  currentPage === p
                    ? 'magpie-accent-gradient font-semibold'
                    : matchedPages.includes(p)
                      ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                      : 'text-[var(--v-muted)] hover:bg-white/[0.06] hover:text-[var(--v-text)]'
                }`}
              >
                <span>Sayfa {p}</span>
                {matchedPages.includes(p) && <span className="h-1.5 w-1.5 rounded-full bg-current" />}
              </button>
            ))}
          </div>
        )}

        <div
          ref={viewportRef}
          tabIndex={0}
          onClick={() => viewportRef.current?.focus()}
          className="flex-1 overflow-auto bg-[#0d1018] px-6 py-6 outline-none"
        >
          {loading && (
            <div className="flex h-full items-center justify-center text-sm text-[var(--v-muted)]">
              PDF yükleniyor...
            </div>
          )}
          {error && (
            <div className="mx-auto mt-16 max-w-md rounded-2xl border border-rose-500/30 bg-rose-500/10 p-5 text-center">
              <div className="text-sm font-semibold text-rose-200">PDF Açılamadı</div>
              <div className="mt-1.5 text-xs text-rose-200/80">{error}</div>
            </div>
          )}
          {!loading && !error && pdfDoc && numPages > 0 && (
            <div className="mx-auto flex flex-col items-center gap-5">
              {Array.from({ length: numPages }, (_, i) => i + 1).map((pageNum) => (
                <PdfPageItem
                  key={pageNum}
                  pdfDoc={pdfDoc}
                  pageNum={pageNum}
                  scale={scale}
                  rotation={rotation}
                  defaultWidth={baseSize.w}
                  defaultHeight={baseSize.h}
                  nightMode={nightMode}
                  isMatch={matchedPages.includes(pageNum)}
                  onVisible={handlePageVisible}
                  registerContainer={registerContainer}
                />
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
