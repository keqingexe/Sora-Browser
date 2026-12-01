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
    console.error('[Vellum UI Error]', error, info);
  }

  override render() {
    if (this.state.hasError) {
      return (
        <div className="flex h-screen w-screen flex-col items-center justify-center bg-[#0B0C10] px-6 text-center text-[#F8FAFC]">
          <h1 className="font-serif text-2xl font-semibold tracking-[0.26em]">VELLUM</h1>
          <p className="mt-2 max-w-md text-xs text-[#94A3B8]">
            Vellum arayüzü oluşturulurken bir çalışma zamanı hatası yakalandı: {this.state.message}
          </p>
          <button
            onClick={() => window.location.reload()}
            className="mt-5 rounded-xl bg-gradient-to-r from-[#FF5E5B] to-[#FF9966] px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-[#FF5E5B]/25 transition-opacity hover:opacity-90"
          >
            Sayfayı Yenile
          </button>
        </div>
      );
    }

    return this.props.children;
  }
}
