import React, { useEffect, useRef, useState } from 'react';
import { renderAsync } from 'docx-preview';
import {
  Download,
  FileText,
  FolderOpen,
  Printer,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';

interface SoraDocxViewerProps {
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

export const SoraDocxViewer: React.FC<SoraDocxViewerProps> = ({
  sourceUrl,
  onOpenOtherDoc,
}) => {
  const [scale, setScale] = useState<number>(1.0);
  const [pageCount, setPageCount] = useState<number>(0);
  const [loading, setLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);
  const hostRef = useRef<HTMLDivElement | null>(null);

  const fileName = extractFilename(sourceUrl);
  const apiUrl = `/api/pdf?src=${encodeURIComponent(sourceUrl)}`;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setPageCount(0);

    fetch(apiUrl, { cache: 'no-store' })
      .then(async (res) => {
        if (!res.ok) {
          throw new Error(`Dosya okunamadı (${res.status})`);
        }
        return await res.blob();
      })
      .then(async (blob) => {
        if (cancelled || !hostRef.current) return;
        hostRef.current.innerHTML = '';
        await renderAsync(blob, hostRef.current, undefined, {
          className: 'sora-docx',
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
        if (cancelled || !hostRef.current) return;
        const pages = hostRef.current.querySelectorAll('section.sora-docx');
        setPageCount(pages.length || 1);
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

  const handleOpenFile = async () => {
    try {
      const res = await fetch('/api/pdf/pick', { cache: 'no-store' });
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
      {/* Modern Sora DOCX Toolbar */}
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-white/10 bg-[var(--v-surface)] px-4 py-2.5">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-[#2563EB] text-white shadow-sm">
            <FileText className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div className="truncate text-xs font-semibold text-[var(--v-text)]" title={fileName}>
              {fileName}
            </div>
            <div className="text-[10.5px] text-[var(--v-muted)]">
              Sora DOCX Okuyucu {pageCount > 0 ? `· ${pageCount} sayfa` : '· Word Belgesi'}
            </div>
          </div>
        </div>

        {/* Zoom Controls */}
        <div className="flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-1.5 py-1">
          <button
            type="button"
            onClick={() => setScale((s) => Math.max(0.5, Number((s - 0.1).toFixed(2))))}
            className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
            title="Uzaklaştır"
          >
            <ZoomOut className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => setScale(1.0)}
            className="px-1.5 font-mono text-[11px] text-[var(--v-text)] hover:text-[var(--v-accent-to)]"
            title="Varsayılan Yakınlaştırma"
          >
            {Math.round(scale * 100)}%
          </button>
          <button
            type="button"
            onClick={() => setScale((s) => Math.min(2.0, Number((s + 0.1).toFixed(2))))}
            className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
            title="Yakınlaştır"
          >
            <ZoomIn className="h-3.5 w-3.5" />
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

      {/* Multi-Page Faithful Word Viewport */}
      <div className="flex-1 overflow-auto bg-[#0d1018] px-4 py-6">
        <style>{`
          .sora-docx-wrapper {
            background: transparent !important;
            padding: 0 !important;
            display: flex !important;
            flex-direction: column !important;
            align-items: center !important;
            gap: 24px !important;
          }
          .sora-docx-wrapper > section.sora-docx {
            color-scheme: light;
            background: #ffffff !important;
            color: #111827 !important;
            box-shadow: 0 18px 48px rgba(0, 0, 0, 0.55) !important;
            border-radius: 6px !important;
            margin-bottom: 0 !important;
            user-select: text !important;
          }
          @media print {
            .sora-docx-wrapper {
              gap: 0 !important;
            }
            .sora-docx-wrapper > section.sora-docx {
              box-shadow: none !important;
              border-radius: 0 !important;
            }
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
        <div
          style={{
            zoom: scale,
            display: error ? 'none' : 'block',
          }}
        >
          <div ref={hostRef} />
        </div>
      </div>
    </div>
  );
};
