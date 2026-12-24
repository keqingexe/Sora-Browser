import React, { useEffect, useMemo, useRef, useState } from 'react';
import { useViewerNavigation } from '../hooks/useViewerNavigation';
import {
  Check,
  Code2,
  Copy,
  Download,
  FileCode,
  FileImage,
  FileJson,
  FileSpreadsheet,
  FileText,
  Film,
  FolderOpen,
  Music,
  RotateCw,
  Search,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';

export type BuiltinFileKind = 'json' | 'csv' | 'text' | 'image' | 'video' | 'audio';

const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg', 'bmp', 'avif', 'ico']);
const VIDEO_EXTS = new Set(['mp4', 'webm', 'mkv', 'ogv', 'mov']);
const AUDIO_EXTS = new Set(['mp3', 'wav', 'flac', 'ogg', 'm4a', 'aac', 'opus']);
const TEXT_EXTS = new Set([
  'txt', 'log', 'md', 'markdown', 'xml', 'yaml', 'yml', 'toml', 'ini', 'conf', 'cfg', 'env',
  'js', 'mjs', 'cjs', 'ts', 'tsx', 'jsx', 'css', 'scss', 'less', 'html', 'htm',
  'py', 'rs', 'go', 'java', 'kt', 'c', 'cpp', 'h', 'hpp', 'cs', 'php', 'rb', 'sh', 'bash', 'zsh', 'sql',
]);

export function detectBuiltinFileKind(url: string): BuiltinFileKind | null {
  const clean = (url || '').trim().split('?')[0].split('#')[0].toLowerCase();
  const isLocal = clean.startsWith('file://');
  const ext = clean.includes('.') ? clean.split('.').pop() || '' : '';
  if (ext === 'json') return 'json';
  if (ext === 'csv' || ext === 'tsv') return 'csv';
  if (isLocal && IMAGE_EXTS.has(ext)) return 'image';
  if (isLocal && VIDEO_EXTS.has(ext)) return 'video';
  if (isLocal && AUDIO_EXTS.has(ext)) return 'audio';
  if (isLocal && TEXT_EXTS.has(ext)) return 'text';
  return null;
}

function extractFilename(url: string): string {
  try {
    const clean = url.split('?')[0].split('#')[0];
    return decodeURIComponent(clean.split('/').pop() || 'dosya');
  } catch {
    return 'dosya';
  }
}

function parseCsvRows(text: string, delimiter: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let inQuotes = false;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQuotes) {
      if (ch === '"' && text[i + 1] === '"') {
        field += '"';
        i++;
      } else if (ch === '"') {
        inQuotes = false;
      } else {
        field += ch;
      }
    } else if (ch === '"') {
      inQuotes = true;
    } else if (ch === delimiter) {
      row.push(field);
      field = '';
    } else if (ch === '\n' || ch === '\r') {
      if (ch === '\r' && text[i + 1] === '\n') i++;
      row.push(field);
      if (row.some((c) => c.length > 0)) rows.push(row);
      row = [];
      field = '';
    } else {
      field += ch;
    }
  }
  row.push(field);
  if (row.some((c) => c.length > 0)) rows.push(row);
  return rows;
}

interface MagpieFileViewerProps {
  sourceUrl: string;
  kind: BuiltinFileKind;
  onOpenOtherFile?: (nextUrl: string) => void;
}

export const MagpieFileViewer: React.FC<MagpieFileViewerProps> = ({
  sourceUrl,
  kind,
  onOpenOtherFile,
}) => {
  const [content, setContent] = useState<string>('');
  const [loading, setLoading] = useState<boolean>(kind === 'json' || kind === 'csv' || kind === 'text');
  const [error, setError] = useState<string | null>(null);
  const [prettyMode, setPrettyMode] = useState<boolean>(true);
  const [searchQuery, setSearchQuery] = useState<string>('');
  const [scale, setScale] = useState<number>(1.0);
  const [rotation, setRotation] = useState<number>(0);
  const [copied, setCopied] = useState<boolean>(false);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const viewportRef = useRef<HTMLDivElement | null>(null);

  useViewerNavigation({
    viewportRef,
    active: !loading && !error,
  });

  const fileName = extractFilename(sourceUrl);
  const apiUrl = `/api/pdf?src=${encodeURIComponent(sourceUrl)}`;

  useEffect(() => {
    if (kind === 'image' || kind === 'video' || kind === 'audio') {
      setLoading(false);
      setError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);

    const token = (window as unknown as { __MAGPIE_IPC_TOKEN__?: string }).__MAGPIE_IPC_TOKEN__ || '';
    fetch(apiUrl, { cache: 'no-store', headers: { 'X-Magpie-Token': token } })
      .then(async (res) => {
        if (!res.ok) throw new Error(`Dosya okunamadı (${res.status})`);
        return await res.text();
      })
      .then((text) => {
        if (cancelled) return;
        setContent(text);
        setLoading(false);
      })
      .catch((err) => {
        if (cancelled) return;
        setError(err instanceof Error ? err.message : 'Dosya açılamadı.');
        setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [apiUrl, kind]);

  // Ctrl+/Ctrl-/Ctrl+0 zoom and Ctrl+F search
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
        searchRef.current?.focus();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const formattedText = useMemo(() => {
    if (kind === 'json' && prettyMode) {
      try {
        return JSON.stringify(JSON.parse(content), null, 2);
      } catch {
        return content;
      }
    }
    return content;
  }, [content, kind, prettyMode]);

  const csvRows = useMemo(() => {
    if (kind !== 'csv' || !prettyMode) return [];
    const delim = fileName.toLowerCase().endsWith('.tsv') ? '\t' : ',';
    return parseCsvRows(content, delim);
  }, [content, kind, prettyMode, fileName]);

  const filteredLines = useMemo(() => {
    const lines = formattedText.split('\n');
    const q = searchQuery.trim().toLowerCase();
    return lines
      .map((line, idx) => ({ num: idx + 1, text: line }))
      .filter((item) => !q || item.text.toLowerCase().includes(q));
  }, [formattedText, searchQuery]);

  const handleCopy = () => {
    navigator.clipboard?.writeText(formattedText).catch(() => {});
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  };

  const handleOpenFile = async () => {
    try {
      const token = (window as unknown as { __MAGPIE_IPC_TOKEN__?: string }).__MAGPIE_IPC_TOKEN__ || '';
      const res = await fetch('/api/pdf/pick', { cache: 'no-store', headers: { 'X-Magpie-Token': token } });
      const data = await res.json();
      if (data?.ok && data.url && onOpenOtherFile) {
        onOpenOtherFile(data.url);
      }
    } catch {
      // ignore
    }
  };

  const handleDownload = () => {
    const a = document.createElement('a');
    a.href = apiUrl;
    a.download = fileName;
    document.body.appendChild(a);
    a.click();
    a.remove();
  };

  const KindIcon =
    kind === 'json'
      ? FileJson
      : kind === 'csv'
        ? FileSpreadsheet
        : kind === 'image'
          ? FileImage
          : kind === 'video'
            ? Film
            : kind === 'audio'
              ? Music
              : kind === 'text'
                ? FileCode
                : FileText;

  return (
    <div className="flex h-full w-full flex-col bg-[var(--v-bg)] text-[var(--v-text)]">
      {/* Toolbar */}
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-white/10 bg-[var(--v-surface)] px-4 py-2">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="magpie-accent-gradient flex h-8 w-8 shrink-0 items-center justify-center rounded-xl shadow-sm">
            <KindIcon className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div className="max-w-[240px] truncate text-xs font-semibold text-[var(--v-text)]" title={fileName}>
              {fileName}
            </div>
            <div className="text-[10.5px] uppercase tracking-wider text-[var(--v-muted)]">
              Magpie {kind} Görüntüleyici
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          {(kind === 'json' || kind === 'csv') && (
            <button
              type="button"
              onClick={() => setPrettyMode((v) => !v)}
              className={`inline-flex items-center gap-1 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition-colors ${
                prettyMode
                  ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                  : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:text-[var(--v-text)]'
              }`}
            >
              <Code2 className="h-3.5 w-3.5" />
              <span>{prettyMode ? (kind === 'csv' ? 'Tablo' : 'Biçimli') : 'Ham'}</span>
            </button>
          )}

          {(kind === 'json' || kind === 'csv' || kind === 'text') && (
            <div className="flex items-center gap-1.5 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1">
              <Search className="h-3.5 w-3.5 text-[var(--v-muted)]" />
              <input
                ref={searchRef}
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Filtrele (Ctrl+F)..."
                className="w-36 bg-transparent text-xs text-[var(--v-text)] outline-none placeholder:text-[var(--v-muted)]/70"
              />
            </div>
          )}

          {kind !== 'audio' && kind !== 'video' && (
            <div className="flex items-center gap-1 rounded-xl border border-white/10 bg-white/[0.04] px-1.5 py-1">
              <button
                type="button"
                onClick={() => setScale((s) => Math.max(0.5, Number((s - 0.1).toFixed(2))))}
                className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
                title="Küçült (Ctrl -)"
              >
                <ZoomOut className="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                onClick={() => setScale(1.0)}
                className="px-1.5 font-mono text-[11px] text-[var(--v-text)]"
                title="Sıfırla (Ctrl 0)"
              >
                {Math.round(scale * 100)}%
              </button>
              <button
                type="button"
                onClick={() => setScale((s) => Math.min(3.0, Number((s + 0.1).toFixed(2))))}
                className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
                title="Büyüt (Ctrl +)"
              >
                <ZoomIn className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          {kind === 'image' && (
            <button
              type="button"
              onClick={() => setRotation((r) => (r + 90) % 360)}
              className="flex h-8 w-8 items-center justify-center rounded-xl border border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              title="90° Döndür"
            >
              <RotateCw className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          {(kind === 'json' || kind === 'csv' || kind === 'text') && (
            <button
              type="button"
              onClick={handleCopy}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-2.5 py-1.5 text-xs font-medium text-[var(--v-text)] hover:bg-white/[0.1]"
            >
              {copied ? <Check className="h-3.5 w-3.5 text-[#34D399]" /> : <Copy className="h-3.5 w-3.5" />}
              <span>{copied ? 'Kopyalandı' : 'Kopyala'}</span>
            </button>
          )}
          {onOpenOtherFile && (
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
          >
            <Download className="h-3.5 w-3.5" />
            <span>İndir</span>
          </button>
        </div>
      </div>

      {/* Content Viewport */}
      <div
        ref={viewportRef}
        tabIndex={0}
        onClick={() => viewportRef.current?.focus()}
        className="flex-1 overflow-auto bg-[#0d1018] p-5 outline-none"
      >
        {loading && (
          <div className="flex h-full items-center justify-center text-sm text-[var(--v-muted)]">
            Yükleniyor...
          </div>
        )}
        {error && (
          <div className="mx-auto mt-16 max-w-md rounded-2xl border border-rose-500/30 bg-rose-500/10 p-5 text-center">
            <div className="text-sm font-semibold text-rose-200">Dosya Açılamadı</div>
            <div className="mt-1.5 text-xs text-rose-200/80">{error}</div>
          </div>
        )}

        {!loading && !error && kind === 'image' && (
          <div className="flex min-h-full items-center justify-center">
            <img
              src={apiUrl}
              alt={fileName}
              style={{
                transform: `scale(${scale}) rotate(${rotation}deg)`,
                transition: 'transform 0.15s ease',
              }}
              className="max-h-[82vh] max-w-[90vw] rounded-xl object-contain shadow-2xl ring-1 ring-white/10"
            />
          </div>
        )}

        {!loading && !error && kind === 'video' && (
          <div className="flex min-h-full items-center justify-center">
            <video
              src={apiUrl}
              controls
              autoPlay
              className="max-h-[82vh] max-w-[92vw] rounded-2xl bg-black shadow-2xl ring-1 ring-white/10"
            />
          </div>
        )}

        {!loading && !error && kind === 'audio' && (
          <div className="flex min-h-full flex-col items-center justify-center gap-4">
            <div className="magpie-accent-gradient flex h-20 w-20 items-center justify-center rounded-3xl shadow-2xl">
              <Music className="h-9 w-9" />
            </div>
            <div className="text-sm font-semibold text-[var(--v-text)]">{fileName}</div>
            <audio src={apiUrl} controls autoPlay className="w-full max-w-md" />
          </div>
        )}

        {!loading && !error && kind === 'csv' && prettyMode && csvRows.length > 0 && (
          <div className="overflow-auto rounded-2xl border border-white/10 bg-[var(--v-surface)]">
            <table
              style={{ fontSize: `${Math.round(12.5 * scale)}px` }}
              className="w-full border-collapse text-left select-text"
            >
              <thead className="sticky top-0 bg-white/[0.06]">
                <tr>
                  {csvRows[0].map((head, i) => (
                    <th
                      key={i}
                      className="border-b border-r border-white/10 px-3 py-2 font-semibold text-[var(--v-text)]"
                    >
                      {head}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {csvRows
                  .slice(1)
                  .filter(
                    (row) =>
                      !searchQuery.trim() ||
                      row.some((cell) => cell.toLowerCase().includes(searchQuery.trim().toLowerCase()))
                  )
                  .map((row, rIdx) => (
                    <tr key={rIdx} className="hover:bg-white/[0.04]">
                      {row.map((cell, cIdx) => (
                        <td
                          key={cIdx}
                          className="border-b border-r border-white/[0.06] px-3 py-1.5 text-[var(--v-muted)]"
                        >
                          {cell}
                        </td>
                      ))}
                    </tr>
                  ))}
              </tbody>
            </table>
          </div>
        )}

        {!loading && !error && (kind === 'json' || kind === 'text' || (kind === 'csv' && !prettyMode)) && (
          <div
            style={{ fontSize: `${Math.round(13 * scale)}px` }}
            className="mx-auto max-w-6xl overflow-auto rounded-2xl border border-white/10 bg-[var(--v-surface)] p-4 font-mono leading-relaxed select-text"
          >
            {filteredLines.map((item) => (
              <div key={item.num} className="flex gap-4 hover:bg-white/[0.03]">
                <span className="w-12 shrink-0 select-none text-right text-[var(--v-muted)]/45">
                  {item.num}
                </span>
                <span className="whitespace-pre-wrap break-all text-[var(--v-text)]">
                  {item.text}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
};
