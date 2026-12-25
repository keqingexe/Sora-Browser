import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  Bot,
  Check,
  Copy,
  Cpu,
  FileText,
  KeyRound,
  Languages,
  ListChecks,
  Loader2,
  RefreshCw,
  Send,
  Settings2,
  ShieldCheck,
  Sparkles,
  Trash2,
  X,
} from 'lucide-react';
import { useTranslation } from '../i18n/LanguageContext';
import { weaselIpc } from '../ipc/weaselBridge';

export type AiProvider = 'ollama' | 'gemini' | 'claude' | 'openai' | 'custom-openai';

interface AiPublicConfig {
  provider: AiProvider;
  ollamaUrl: string;
  ollamaModel: string;
  apiModel: string;
  customEndpoint: string;
  hasApiKey: boolean;
  apiKeyHint: string;
}

export interface AiPageContext {
  title: string;
  url: string;
  text: string;
}

interface ChatItem {
  id: string;
  role: 'user' | 'assistant';
  content: string;
}

interface AiSidebarProps {
  isOpen: boolean;
  activeTabId: string;
  activeTabTitle: string;
  activeTabUrl: string;
  pageContext: AiPageContext | null;
  onClose: () => void;
}

const DEFAULT_API_MODELS: Record<Exclude<AiProvider, 'ollama'>, string> = {
  gemini: 'gemini-2.5-flash',
  claude: 'claude-sonnet-4-20250514',
  openai: 'gpt-4o-mini',
  'custom-openai': 'deepseek-chat',
};

function getIpcToken(): string {
  return (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
}

export const AiSidebar: React.FC<AiSidebarProps> = ({
  isOpen,
  activeTabId,
  activeTabTitle,
  activeTabUrl,
  pageContext,
  onClose,
}) => {
  const { t } = useTranslation();
  const [config, setConfig] = useState<AiPublicConfig>({
    provider: 'ollama',
    ollamaUrl: 'http://127.0.0.1:11434',
    ollamaModel: 'llama3.2',
    apiModel: 'gemini-2.5-flash',
    customEndpoint: '',
    hasApiKey: false,
    apiKeyHint: '',
  });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [ollamaModels, setOllamaModels] = useState<string[]>([]);
  const [loadingModels, setLoadingModels] = useState(false);
  const [ollamaError, setOllamaError] = useState<string | null>(null);
  const [apiKeyDraft, setApiKeyDraft] = useState('');
  const [savingConfig, setSavingConfig] = useState(false);
  const [savedToast, setSavedToast] = useState(false);

  const [includePage, setIncludePage] = useState(true);
  const [messages, setMessages] = useState<ChatItem[]>([]);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const pendingActionRef = useRef<string | null>(null);
  const chatEndRef = useRef<HTMLDivElement | null>(null);

  const isLocalMode = config.provider === 'ollama';

  const fetchConfig = useCallback(async () => {
    try {
      const res = await fetch('/api/ai/config', {
        cache: 'no-store',
        headers: { 'X-Weasel-Token': getIpcToken() },
      });
      const data = await res.json();
      if (data?.ok && data?.config) {
        setConfig(data.config);
      }
    } catch {
      // ignore on dev preview
    }
  }, []);

  const fetchOllamaModels = useCallback(async () => {
    setLoadingModels(true);
    setOllamaError(null);
    try {
      const res = await fetch('/api/ai/ollama-models', {
        cache: 'no-store',
        headers: { 'X-Weasel-Token': getIpcToken() },
      });
      const data = await res.json();
      if (data?.ok && Array.isArray(data.models)) {
        setOllamaModels(data.models);
        if (data.models.length > 0) {
          setConfig((prev) =>
            data.models.includes(prev.ollamaModel)
              ? prev
              : { ...prev, ollamaModel: data.models[0] }
          );
        }
      } else {
        setOllamaModels([]);
        setOllamaError(data?.error || t('aiOllamaNotFound'));
      }
    } catch {
      setOllamaError(t('aiOllamaConnectError'));
    } finally {
      setLoadingModels(false);
    }
  }, [t]);

  useEffect(() => {
    if (!isOpen) return;
    void fetchConfig();
  }, [isOpen, fetchConfig]);

  useEffect(() => {
    if (isOpen && config.provider === 'ollama') {
      void fetchOllamaModels();
    }
  }, [isOpen, config.provider, fetchOllamaModels]);

  useEffect(() => {
    chatEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages, sending]);

  const persistConfig = useCallback(
    async (patch: Partial<AiPublicConfig> & { apiKey?: string }) => {
      setSavingConfig(true);
      setError(null);
      try {
        const res = await fetch('/api/ai/config', {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'X-Weasel-Token': getIpcToken(),
          },
          body: JSON.stringify(patch),
        });
        const data = await res.json();
        if (data?.ok && data?.config) {
          setConfig(data.config);
          if (patch.apiKey !== undefined) setApiKeyDraft('');
          setSavedToast(true);
          setTimeout(() => setSavedToast(false), 1800);
        } else if (data?.error) {
          setError(data.error);
        }
      } catch {
        setError(t('aiSaveSettingsError'));
      } finally {
        setSavingConfig(false);
      }
    },
    [t]
  );

  const sendPrompt = useCallback(
    async (promptText: string, explicitCtx?: AiPageContext | null) => {
      const clean = promptText.trim();
      if (!clean || sending) return;
      setError(null);
      const userMsg: ChatItem = {
        id: `u-${Date.now()}`,
        role: 'user',
        content: clean,
      };
      const nextHistory = [...messages, userMsg];
      setMessages(nextHistory);
      setInput('');
      setSending(true);

      const ctxToSend =
        explicitCtx !== undefined
          ? explicitCtx
          : includePage && activeTabUrl.startsWith('http')
            ? pageContext || { title: activeTabTitle, url: activeTabUrl, text: '' }
            : null;

      try {
        const res = await fetch('/api/ai/chat', {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'X-Weasel-Token': getIpcToken(),
          },
          body: JSON.stringify({
            messages: nextHistory.slice(-16).map((m) => ({ role: m.role, content: m.content })),
            pageContext: ctxToSend,
          }),
        });
        const data = await res.json();
        if (data?.ok && typeof data.reply === 'string') {
          setMessages((prev) => [
            ...prev,
            { id: `a-${Date.now()}`, role: 'assistant', content: data.reply },
          ]);
        } else {
          setError(data?.error || t('aiReplyError'));
        }
      } catch {
        setError(t('aiConnectionError'));
      } finally {
        setSending(false);
      }
    },
    [activeTabTitle, activeTabUrl, includePage, messages, pageContext, sending, t]
  );

  // When a quick page action requested fresh page text and it arrives, fire the prompt automatically
  useEffect(() => {
    if (!pendingActionRef.current || !pageContext) return;
    const prompt = pendingActionRef.current;
    pendingActionRef.current = null;
    void sendPrompt(prompt, pageContext);
  }, [pageContext, sendPrompt]);

  const triggerPageAction = useCallback(
    (prompt: string) => {
      if (sending) return;
      if (activeTabUrl.startsWith('http')) {
        pendingActionRef.current = prompt;
        weaselIpc.send({ domain: 'tab', payload: { action: 'extractPageText', tab_id: activeTabId } });
        // Fallback if page extraction doesn't respond within 700ms
        setTimeout(() => {
          if (pendingActionRef.current === prompt) {
            pendingActionRef.current = null;
            void sendPrompt(prompt, {
              title: activeTabTitle,
              url: activeTabUrl,
              text: pageContext?.text || '',
            });
          }
        }, 700);
      } else {
        void sendPrompt(prompt, null);
      }
    },
    [activeTabId, activeTabTitle, activeTabUrl, pageContext?.text, sendPrompt, sending]
  );

  if (!isOpen) return null;

  const activeModelLabel =
    config.provider === 'ollama'
      ? `Ollama · ${config.ollamaModel}`
      : `${config.provider.toUpperCase()} · ${config.apiModel}`;

  return (
    <aside className="flex h-full w-[372px] shrink-0 flex-col overflow-hidden rounded-2xl border border-white/10 bg-[var(--v-surface)]/95 text-[var(--v-text)] shadow-2xl">
      {/* Header */}
      <div className="flex items-center justify-between border-b border-white/10 px-3.5 py-2.5">
        <div className="flex min-w-0 items-center gap-2">
          <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-[var(--v-accent-soft)] text-[var(--v-accent-solid)]">
            <Sparkles className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              <span className="text-xs font-semibold text-[var(--v-text)]">Weasel AI</span>
              <span className="rounded bg-white/[0.07] px-1.5 py-0.5 font-mono text-[9.5px] text-[var(--v-muted)]">
                {isLocalMode ? t('aiLocalBadge') : 'API'}
              </span>
            </div>
            <p className="truncate font-mono text-[10px] text-[var(--v-muted)]">
              {activeModelLabel}
            </p>
          </div>
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setSettingsOpen((v) => !v)}
            title={t('aiSettingsTooltip')}
            className={`flex h-7 w-7 items-center justify-center rounded-lg transition-colors ${
              settingsOpen
                ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-solid)]'
                : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
            }`}
          >
            <Settings2 className="h-3.5 w-3.5" />
          </button>
          {messages.length > 0 && (
            <button
              type="button"
              onClick={() => {
                setMessages([]);
                setError(null);
              }}
              title={t('aiClearChatTooltip')}
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
          <button
            type="button"
            onClick={onClose}
            title={t('close')}
            className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Mode Switcher: Local Ollama vs BYOK API */}
      <div className="border-b border-white/10 px-3 py-2">
        <div className="grid grid-cols-2 gap-1 rounded-xl bg-white/[0.04] p-1">
          <button
            type="button"
            onClick={() => void persistConfig({ provider: 'ollama' })}
            className={`flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11px] font-medium transition-colors ${
              isLocalMode
                ? 'weasel-accent-gradient shadow-sm'
                : 'text-[var(--v-muted)] hover:text-[var(--v-text)]'
            }`}
          >
            <Cpu className="h-3.5 w-3.5" />
            <span>{t('aiLocalOllamaTab')}</span>
          </button>
          <button
            type="button"
            onClick={() => {
              const nextProvider: AiProvider =
                config.provider === 'ollama' ? 'gemini' : config.provider;
              void persistConfig({ provider: nextProvider });
              if (!config.hasApiKey) setSettingsOpen(true);
            }}
            className={`flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11px] font-medium transition-colors ${
              !isLocalMode
                ? 'weasel-accent-gradient shadow-sm'
                : 'text-[var(--v-muted)] hover:text-[var(--v-text)]'
            }`}
          >
            <KeyRound className="h-3.5 w-3.5" />
            <span>{t('aiApiTab')}</span>
          </button>
        </div>
      </div>

      {/* Collapsible Provider Settings */}
      {settingsOpen && (
        <div className="space-y-2.5 border-b border-white/10 bg-black/20 px-3.5 py-3 text-xs">
          {isLocalMode ? (
            <>
              <div className="flex items-center gap-1.5 text-[11px] text-emerald-400">
                <ShieldCheck className="h-3.5 w-3.5 shrink-0" />
                <span>{t('aiLocalOnlyNote')}</span>
              </div>
              <div>
                <label className="mb-1 block text-[10.5px] text-[var(--v-muted)]">
                  {t('aiOllamaUrlLabel')}
                </label>
                <input
                  type="text"
                  value={config.ollamaUrl}
                  onChange={(e) => setConfig((c) => ({ ...c, ollamaUrl: e.target.value }))}
                  placeholder="http://127.0.0.1:11434"
                  className="w-full rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-border)]"
                />
              </div>
              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-[10.5px] text-[var(--v-muted)]">{t('aiModelLabel')}</label>
                  <button
                    type="button"
                    onClick={() => void fetchOllamaModels()}
                    className="inline-flex items-center gap-1 text-[10.5px] text-[var(--v-accent-to)] hover:underline"
                  >
                    <RefreshCw className={`h-3 w-3 ${loadingModels ? 'animate-spin' : ''}`} />
                    <span>{t('aiScanModelsBtn')}</span>
                  </button>
                </div>
                {ollamaModels.length > 0 ? (
                  <select
                    value={config.ollamaModel}
                    onChange={(e) => setConfig((c) => ({ ...c, ollamaModel: e.target.value }))}
                    className="w-full rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-border)]"
                  >
                    {ollamaModels.map((m) => (
                      <option key={m} value={m}>
                        {m}
                      </option>
                    ))}
                  </select>
                ) : (
                  <input
                    type="text"
                    value={config.ollamaModel}
                    onChange={(e) => setConfig((c) => ({ ...c, ollamaModel: e.target.value }))}
                    placeholder="llama3.2, qwen2.5, gemma3..."
                    className="w-full rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-border)]"
                  />
                )}
                {ollamaError && (
                  <p className="mt-1 text-[10.5px] text-amber-400">{ollamaError}</p>
                )}
              </div>
              <button
                type="button"
                disabled={savingConfig}
                onClick={() =>
                  void persistConfig({
                    provider: 'ollama',
                    ollamaUrl: config.ollamaUrl,
                    ollamaModel: config.ollamaModel,
                  })
                }
                className="weasel-accent-gradient flex w-full items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11.5px] font-semibold"
              >
                {savedToast ? <Check className="h-3.5 w-3.5" /> : null}
                <span>{savedToast ? t('savedBtn') : t('aiSaveOllamaBtn')}</span>
              </button>
            </>
          ) : (
            <>
              <div>
                <label className="mb-1 block text-[10.5px] text-[var(--v-muted)]">
                  {t('aiApiProviderLabel')}
                </label>
                <div className="grid grid-cols-2 gap-1">
                  {(
                    [
                      { id: 'gemini', label: 'Google Gemini' },
                      { id: 'claude', label: 'Anthropic Claude' },
                      { id: 'openai', label: 'OpenAI' },
                      { id: 'custom-openai', label: t('aiCustomProviderLabel') },
                    ] as const
                  ).map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() =>
                        setConfig((c) => ({
                          ...c,
                          provider: item.id,
                          apiModel: DEFAULT_API_MODELS[item.id],
                        }))
                      }
                      className={`rounded-lg border px-2 py-1.5 text-[10.5px] font-medium transition-colors ${
                        config.provider === item.id
                          ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-text)]'
                          : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:text-[var(--v-text)]'
                      }`}
                    >
                      {item.label}
                    </button>
                  ))}
                </div>
              </div>

              {config.provider === 'custom-openai' && (
                <div>
                  <label className="mb-1 block text-[10.5px] text-[var(--v-muted)]">
                    {t('aiCustomEndpointLabel')}
                  </label>
                  <input
                    type="text"
                    value={config.customEndpoint}
                    onChange={(e) => setConfig((c) => ({ ...c, customEndpoint: e.target.value }))}
                    placeholder="https://openrouter.ai/api/v1"
                    className="w-full rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-border)]"
                  />
                </div>
              )}

              <div>
                <label className="mb-1 block text-[10.5px] text-[var(--v-muted)]">
                  {t('aiModelNameLabel')}
                </label>
                <input
                  type="text"
                  value={config.apiModel}
                  onChange={(e) => setConfig((c) => ({ ...c, apiModel: e.target.value }))}
                  placeholder="gemini-2.5-flash / claude-sonnet-4-20250514"
                  className="w-full rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-border)]"
                />
              </div>

              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-[10.5px] text-[var(--v-muted)]">
                    {t('aiApiKeyLabel')}
                  </label>
                  {config.hasApiKey && (
                    <span className="font-mono text-[10px] text-emerald-400">
                      {t('aiApiKeySavedLabel')} ({config.apiKeyHint})
                    </span>
                  )}
                </div>
                <input
                  type="password"
                  value={apiKeyDraft}
                  onChange={(e) => setApiKeyDraft(e.target.value)}
                  placeholder={
                    config.hasApiKey
                      ? t('aiApiKeyReplacePlaceholder')
                      : t('aiApiKeyPlaceholder')
                  }
                  className="w-full rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1.5 font-mono text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-border)]"
                />
              </div>

              <div className="flex gap-1.5">
                <button
                  type="button"
                  disabled={savingConfig}
                  onClick={() =>
                    void persistConfig({
                      provider: config.provider,
                      apiModel: config.apiModel,
                      customEndpoint: config.customEndpoint,
                      ...(apiKeyDraft.trim() ? { apiKey: apiKeyDraft.trim() } : {}),
                    })
                  }
                  className="weasel-accent-gradient flex flex-1 items-center justify-center gap-1.5 rounded-lg py-1.5 text-[11.5px] font-semibold"
                >
                  {savedToast ? <Check className="h-3.5 w-3.5" /> : null}
                  <span>{savedToast ? t('savedBtn') : t('aiSaveApiBtn')}</span>
                </button>
                {config.hasApiKey && (
                  <button
                    type="button"
                    onClick={() => void persistConfig({ apiKey: '' })}
                    className="rounded-lg border border-white/10 px-2.5 py-1.5 text-[11px] text-rose-400 hover:bg-rose-500/10"
                  >
                    {t('deleteBtn')}
                  </button>
                )}
              </div>
            </>
          )}
        </div>
      )}

      {/* Quick Page Actions */}
      <div className="border-b border-white/10 px-3 py-2">
        <div className="mb-1.5 flex items-center justify-between">
          <label className="flex cursor-pointer items-center gap-1.5 text-[10.5px] text-[var(--v-muted)]">
            <input
              type="checkbox"
              checked={includePage}
              onChange={(e) => setIncludePage(e.target.checked)}
              className="accent-[var(--v-accent-solid)]"
            />
            <span className="max-w-[240px] truncate">
              {t('aiPageContextLabel')}: {activeTabTitle || t('aiOpenTabFallback')}
            </span>
          </label>
        </div>
        <div className="grid grid-cols-3 gap-1.5">
          <button
            type="button"
            disabled={sending}
            onClick={() => triggerPageAction(t('aiSummarizePrompt'))}
            className="flex items-center justify-center gap-1 rounded-lg border border-white/10 bg-white/[0.04] px-2 py-1.5 text-[10.5px] font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] disabled:opacity-50"
          >
            <FileText className="h-3 w-3 text-[var(--v-accent-to)]" />
            <span>{t('aiSummarizeBtn')}</span>
          </button>
          <button
            type="button"
            disabled={sending}
            onClick={() => triggerPageAction(t('aiTranslatePrompt'))}
            className="flex items-center justify-center gap-1 rounded-lg border border-white/10 bg-white/[0.04] px-2 py-1.5 text-[10.5px] font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] disabled:opacity-50"
          >
            <Languages className="h-3 w-3 text-[var(--v-accent-to)]" />
            <span>{t('aiTranslateBtn')}</span>
          </button>
          <button
            type="button"
            disabled={sending}
            onClick={() => triggerPageAction(t('aiKeyPointsPrompt'))}
            className="flex items-center justify-center gap-1 rounded-lg border border-white/10 bg-white/[0.04] px-2 py-1.5 text-[10.5px] font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] disabled:opacity-50"
          >
            <ListChecks className="h-3 w-3 text-[var(--v-accent-to)]" />
            <span>{t('aiKeyPointsBtn')}</span>
          </button>
        </div>
      </div>

      {/* Messages */}
      <div className="flex-1 space-y-3 overflow-y-auto px-3.5 py-3 select-text">
        {messages.length === 0 ? (
          <div className="flex h-full flex-col items-center justify-center gap-2 text-center text-[var(--v-muted)]">
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-[var(--v-accent-soft)] text-[var(--v-accent-solid)]">
              <Bot className="h-5 w-5" />
            </div>
            <p className="text-xs font-semibold text-[var(--v-text)]">{t('aiReadyTitle')}</p>
            <p className="max-w-[260px] text-[11px] leading-relaxed">
              {isLocalMode ? t('aiReadyLocalDesc') : t('aiReadyApiDesc')}
            </p>
            <button
              type="button"
              onClick={() => setSettingsOpen(true)}
              className="mt-1 rounded-lg border border-white/10 bg-white/[0.05] px-3 py-1 text-[11px] text-[var(--v-text)] hover:bg-white/[0.1]"
            >
              {t('aiConfigureBtn')}
            </button>
          </div>
        ) : (
          messages.map((m) => (
            <div
              key={m.id}
              className={`flex flex-col ${m.role === 'user' ? 'items-end' : 'items-start'}`}
            >
              <div
                className={`max-w-[92%] whitespace-pre-wrap rounded-2xl px-3 py-2 text-xs leading-relaxed ${
                  m.role === 'user'
                    ? 'weasel-accent-gradient rounded-br-sm'
                    : 'rounded-bl-sm border border-white/10 bg-white/[0.05] text-[var(--v-text)]'
                }`}
              >
                {m.content}
              </div>
              {m.role === 'assistant' && (
                <button
                  type="button"
                  onClick={() => {
                    void navigator.clipboard?.writeText(m.content);
                    setCopiedId(m.id);
                    setTimeout(() => setCopiedId(null), 1500);
                  }}
                  className="mt-1 inline-flex items-center gap-1 text-[10px] text-[var(--v-muted)] hover:text-[var(--v-text)]"
                >
                  {copiedId === m.id ? (
                    <>
                      <Check className="h-3 w-3 text-emerald-400" />
                      <span>{t('copiedBtn')}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="h-3 w-3" />
                      <span>{t('copyBtn')}</span>
                    </>
                  )}
                </button>
              )}
            </div>
          ))
        )}

        {sending && (
          <div className="flex items-center gap-2 text-xs text-[var(--v-muted)]">
            <Loader2 className="h-3.5 w-3.5 animate-spin text-[var(--v-accent-solid)]" />
            <span>{t('aiThinking')}</span>
          </div>
        )}

        {error && (
          <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-[11px] text-rose-300">
            {error}
          </div>
        )}
        <div ref={chatEndRef} />
      </div>

      {/* Composer */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (includePage && activeTabUrl.startsWith('http') && !pageContext?.text) {
            triggerPageAction(input);
          } else {
            void sendPrompt(input);
          }
        }}
        className="border-t border-white/10 p-2.5"
      >
        <div className="flex items-end gap-1.5 rounded-xl border border-white/10 bg-[var(--v-input-bg)] px-2.5 py-1.5 focus-within:border-[var(--v-accent-border)]">
          <textarea
            rows={1}
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault();
                if (includePage && activeTabUrl.startsWith('http') && !pageContext?.text) {
                  triggerPageAction(input);
                } else {
                  void sendPrompt(input);
                }
              }
            }}
            placeholder={t('aiAskPlaceholder')}
            className="max-h-24 flex-1 resize-none bg-transparent py-1 text-xs text-[var(--v-text)] placeholder-[var(--v-muted)] outline-none"
          />
          <button
            type="submit"
            disabled={sending || !input.trim()}
            className="weasel-accent-gradient flex h-7 w-7 shrink-0 items-center justify-center rounded-lg transition-opacity disabled:opacity-40"
          >
            <Send className="h-3.5 w-3.5" />
          </button>
        </div>
      </form>
    </aside>
  );
};
