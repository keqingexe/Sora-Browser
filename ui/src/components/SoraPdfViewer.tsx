import React, { useEffect, useRef, useState } from 'react';
import * as pdfjsLib from 'pdfjs-dist';
import pdfWorkerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import {
  ChevronLeft,
  ChevronRight,
  Download,
  FileText,
  FolderOpen,
  Printer,
  RotateCw,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';

pdfjsLib.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

interface SoraPdfViewerProps {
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
    setPageSize({
      w: Math.floor(defaultWidth * scale),
      h: Math.floor(defaultHeight * scale),
    });
  }, [defaultWidth, defaultHeight, scale]);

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
      { rootMargin: '800px 0px 800px 0px', threshold: [0.01, 0.4] }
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
          canvas,
        });
        await activeTask.promise;
      } catch (err) {
        if (!cancelled && err && (err as { name?: string }).name !== 'RenderingCancelledException') {
          console.error(`[SORA-PDF] Page ${pageNum} render error:`, err);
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
      className="relative overflow-hidden rounded-lg bg-white shadow-[0_14px_40px_rgba(0,0,0,0.55)] ring-1 ring-white/10"
    >
      <canvas ref={canvasRef} className="block" />
    </div>
  );
};

export const SoraPdfViewer: React.FC<SoraPdfViewerProps> = ({
  sourceUrl,
  onOpenOtherPdf,
}) => {
  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [numPages, setNumPages] = useState(0);
  const [currentPage, setCurrentPage] = useState(1);
  const [baseSize, setBaseSize] = useState<{ w: number; h: number }>({ w: 595, h: 842 });
  const [scale, setScale] = useState(1.25);
  const [rotation, setRotation] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const pageContainersRef = useRef<Map<number, HTMLDivElement>>(new Map());

  const fileName = extractFilename(sourceUrl);
  const apiUrl = `/api/pdf?src=${encodeURIComponent(sourceUrl)}`;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setPdfDoc(null);
    setNumPages(0);
    setCurrentPage(1);

    let loadingTask: pdfjsLib.PDFDocumentLoadingTask | null = null;

    fetch(apiUrl, { cache: 'no-store' })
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
          useSystemFonts: true,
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

  const registerContainer = React.useCallback((pageNum: number, el: HTMLDivElement | null) => {
    if (el) pageContainersRef.current.set(pageNum, el);
    else pageContainersRef.current.delete(pageNum);
  }, []);

  const handlePageVisible = React.useCallback((pageNum: number) => {
    setCurrentPage(pageNum);
  }, []);

  const jumpToPage = (page: number) => {
    const clamped = Math.max(1, Math.min(numPages || 1, page));
    setCurrentPage(clamped);
    const el = pageContainersRef.current.get(clamped);
    el?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  };

  const handleOpenFile = async () => {
    try {
      const res = await fetch('/api/pdf/pick', { cache: 'no-store' });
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
      {/* Modern Sora PDF Toolbar */}
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-white/10 bg-[var(--v-surface)] px-4 py-2.5">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="sora-accent-gradient flex h-8 w-8 shrink-0 items-center justify-center rounded-xl shadow-sm">
            <FileText className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div className="truncate text-xs font-semibold text-[var(--v-text)]" title={fileName}>
              {fileName}
            </div>
            <div className="text-[10.5px] text-[var(--v-muted)]">
              Sora PDF Okuyucu {numPages > 0 ? `· ${numPages} sayfa` : ''}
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
            <span className="px-1.5 font-mono text-[11px] text-[var(--v-text)]">
              {numPages > 0 ? `${currentPage} / ${numPages}` : '—'}
            </span>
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
              onClick={() => setScale((s) => Math.max(0.5, Number((s - 0.15).toFixed(2))))}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              title="Uzaklaştır"
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => setScale(1.25)}
              className="px-1.5 font-mono text-[11px] text-[var(--v-text)] hover:text-[var(--v-accent-to)]"
              title="Varsayılan Yakınlaştırma"
            >
              {Math.round(scale * 100)}%
            </button>
            <button
              type="button"
              onClick={() => setScale((s) => Math.min(3.0, Number((s + 0.15).toFixed(2))))}
              className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              title="Yakınlaştır"
            >
              <ZoomIn className="h-3.5 w-3.5" />
            </button>
          </div>

          <button
            type="button"
            onClick={() => setRotation((r) => (r + 90) % 360)}
            className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
            title="90° Döndür"
          >
            <RotateCw className="h-3.5 w-3.5" />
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

      {/* PDF Canvas Viewport */}
      <div className="flex-1 overflow-auto bg-[#0d1018] px-6 py-6">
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
                onVisible={handlePageVisible}
                registerContainer={registerContainer}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
