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

export const SoraPdfViewer: React.FC<SoraPdfViewerProps> = ({
  sourceUrl,
  onOpenOtherPdf,
}) => {
  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [numPages, setNumPages] = useState(0);
  const [currentPage, setCurrentPage] = useState(1);
  const [scale, setScale] = useState(1.25);
  const [rotation, setRotation] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const pageRefs = useRef<Map<number, HTMLCanvasElement>>(new Map());
  const renderTasksRef = useRef<Map<number, pdfjsLib.RenderTask>>(new Map());

  const fileName = extractFilename(sourceUrl);
  const apiUrl = `/api/pdf?src=${encodeURIComponent(sourceUrl)}`;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setPdfDoc(null);
    setNumPages(0);
    setCurrentPage(1);

    const loadingTask = pdfjsLib.getDocument({
      url: apiUrl,
      withCredentials: false,
    });

    loadingTask.promise
      .then((doc) => {
        if (cancelled) {
          return;
        }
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
      void loadingTask.destroy();
    };
  }, [apiUrl]);

  useEffect(() => {
    if (!pdfDoc || numPages === 0) return;
    let cancelled = false;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    const renderAll = async () => {
      for (let pageNum = 1; pageNum <= numPages; pageNum++) {
        if (cancelled) return;
        const canvas = pageRefs.current.get(pageNum);
        if (!canvas) continue;
        try {
          const prevTask = renderTasksRef.current.get(pageNum);
          if (prevTask) {
            prevTask.cancel();
          }
          const page = await pdfDoc.getPage(pageNum);
          if (cancelled) return;
          const viewport = page.getViewport({ scale, rotation });
          const ctx = canvas.getContext('2d');
          if (!ctx) continue;

          canvas.width = Math.floor(viewport.width * dpr);
          canvas.height = Math.floor(viewport.height * dpr);
          canvas.style.width = `${Math.floor(viewport.width)}px`;
          canvas.style.height = `${Math.floor(viewport.height)}px`;

          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          const task = page.render({ canvasContext: ctx, viewport, canvas });
          renderTasksRef.current.set(pageNum, task);
          await task.promise;
        } catch {
          // Ignore cancelled render task
        }
      }
    };

    void renderAll();
    return () => {
      cancelled = true;
      renderTasksRef.current.forEach((t) => {
        try {
          t.cancel();
        } catch {
          // ignore
        }
      });
      renderTasksRef.current.clear();
    };
  }, [pdfDoc, numPages, scale, rotation]);

  const jumpToPage = (page: number) => {
    const clamped = Math.max(1, Math.min(numPages || 1, page));
    setCurrentPage(clamped);
    const canvas = pageRefs.current.get(clamped);
    canvas?.scrollIntoView({ behavior: 'smooth', block: 'start' });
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
    a.download = fileName.endsWith('.pdf') ? fileName : `${fileName}.pdf`;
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
      <div
        ref={containerRef}
        className="flex-1 overflow-auto bg-[#0d1018] px-6 py-6"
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
        {!loading && !error && numPages > 0 && (
          <div className="mx-auto flex flex-col items-center gap-5">
            {Array.from({ length: numPages }, (_, i) => i + 1).map((pageNum) => (
              <div
                key={pageNum}
                className="overflow-hidden rounded-lg bg-white shadow-[0_14px_40px_rgba(0,0,0,0.55)] ring-1 ring-white/10"
              >
                <canvas
                  ref={(el) => {
                    if (el) pageRefs.current.set(pageNum, el);
                    else pageRefs.current.delete(pageNum);
                  }}
                />
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
