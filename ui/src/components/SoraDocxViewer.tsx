import React, { useEffect, useState } from 'react';
import mammoth from 'mammoth';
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
  const [html, setHtml] = useState<string>('');
  const [scale, setScale] = useState<number>(1.0);
  const [loading, setLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);

  const fileName = extractFilename(sourceUrl);
  const apiUrl = `/api/pdf?src=${encodeURIComponent(sourceUrl)}`;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setHtml('');

    fetch(apiUrl, { cache: 'no-store' })
      .then(async (res) => {
        if (!res.ok) {
          throw new Error(`Dosya okunamadı (${res.status})`);
        }
        return await res.arrayBuffer();
      })
      .then(async (arrayBuffer) => {
        const result = await mammoth.convertToHtml({ arrayBuffer });
        if (cancelled) return;
        setHtml(result.value || '<p>Bu belge boş görünüyor.</p>');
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
    a.download = fileName.endsWith('.docx') ? fileName : `${fileName}.docx`;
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
              Sora DOCX Okuyucu · Word Belgesi
            </div>
          </div>
        </div>

        {/* Zoom Controls */}
        <div className="flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-1.5 py-1">
          <button
            type="button"
            onClick={() => setScale((s) => Math.max(0.7, Number((s - 0.1).toFixed(2))))}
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

      {/* A4 Paper Document Viewport */}
      <div className="flex-1 overflow-auto bg-[#0d1018] px-6 py-8">
        {loading && (
          <div className="flex h-full items-center justify-center text-sm text-[var(--v-muted)]">
            Belge yükleniyor...
          </div>
        )}
        {error && (
          <div className="mx-auto mt-16 max-w-md rounded-2xl border border-rose-500/30 bg-rose-500/10 p-5 text-center">
            <div className="text-sm font-semibold text-rose-200">Belge Açılamadı</div>
            <div className="mt-1.5 text-xs text-rose-200/80">{error}</div>
          </div>
        )}
        {!loading && !error && (
          <div
            style={{
              width: `${Math.round(816 * scale)}px`,
              fontSize: `${Math.round(15 * scale)}px`,
            }}
            className="mx-auto min-h-[1056px] rounded-xl bg-white px-14 py-12 text-[#111827] shadow-[0_18px_48px_rgba(0,0,0,0.55)] ring-1 ring-white/10 select-text"
          >
            <style>{`
              .sora-docx-body h1 { font-size: 1.85em; font-weight: 700; margin: 0.7em 0 0.4em; color: #0f172a; }
              .sora-docx-body h2 { font-size: 1.45em; font-weight: 700; margin: 0.7em 0 0.35em; color: #1e293b; }
              .sora-docx-body h3 { font-size: 1.2em; font-weight: 600; margin: 0.6em 0 0.3em; color: #1e293b; }
              .sora-docx-body p { margin: 0.55em 0; line-height: 1.65; }
              .sora-docx-body ul, .sora-docx-body ol { margin: 0.5em 0 0.5em 1.5em; }
              .sora-docx-body ul { list-style: disc; }
              .sora-docx-body ol { list-style: decimal; }
              .sora-docx-body li { margin: 0.25em 0; line-height: 1.6; }
              .sora-docx-body table { border-collapse: collapse; width: 100%; margin: 1em 0; }
              .sora-docx-body th, .sora-docx-body td { border: 1px solid #cbd5e1; padding: 6px 10px; text-align: left; }
              .sora-docx-body th { background: #f1f5f9; font-weight: 600; }
              .sora-docx-body img { max-width: 100%; height: auto; border-radius: 6px; margin: 0.6em 0; }
              .sora-docx-body a { color: #2563eb; text-decoration: underline; }
            `}</style>
            <div
              className="sora-docx-body"
              dangerouslySetInnerHTML={{ __html: html }}
            />
          </div>
        )}
      </div>
    </div>
  );
};
