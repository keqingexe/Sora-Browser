import React from 'react';

interface ErrorBoundaryState {
  hasError: boolean;
  message: string;
}

export class ErrorBoundary extends React.Component<
  { children: React.ReactNode },
  ErrorBoundaryState
> {
  constructor(props: { children: React.ReactNode }) {
    super(props);
    this.state = { hasError: false, message: '' };
  }

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { hasError: true, message: error?.message || 'Beklenmeyen bir hata oluştu.' };
  }

  override componentDidCatch(error: Error, info: React.ErrorInfo): void {
    console.error('[Weasel UI Error]', error, info);
  }

  override render() {
    if (this.state.hasError) {
      return (
        <div className="flex h-screen w-screen flex-col items-center justify-center bg-[var(--v-bg)] px-6 text-center text-[var(--v-text)]">
          <h1 className="font-serif text-2xl font-semibold tracking-[0.26em]">WEASEL</h1>
          <p className="mt-2 max-w-md text-xs text-[var(--v-muted)]">
            Weasel arayüzü oluşturulurken bir çalışma zamanı hatası yakalandı: {this.state.message}
          </p>
          <button
            onClick={() => window.location.reload()}
            className="mt-5 rounded-xl weasel-accent-gradient px-4 py-2 text-xs font-semibold shadow-lg shadow-[var(--v-accent-glow)] transition-opacity hover:opacity-90"
          >
            Sayfayı Yenile
          </button>
        </div>
      );
    }

    return this.props.children;
  }
}
