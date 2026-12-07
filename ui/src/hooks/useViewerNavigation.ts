import { useEffect, type RefObject } from 'react';

interface ViewerNavigationOptions {
  viewportRef: RefObject<HTMLDivElement | null>;
  active?: boolean;
  onPrevPage?: () => void;
  onNextPage?: () => void;
}

/**
 * Enables ArrowUp/Down/Left/Right, PageUp/PageDown, Space, and Home/End
 * scrolling & page navigation inside built-in document/file viewers.
 */
export function useViewerNavigation({
  viewportRef,
  active = true,
  onPrevPage,
  onNextPage,
}: ViewerNavigationOptions) {
  useEffect(() => {
    if (!active) return;

    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (e.ctrlKey || e.metaKey || e.altKey) return;

      const vp = viewportRef.current;
      if (!vp) return;

      const stepY = 96;
      const stepX = 96;
      const pageStep = Math.max(200, Math.floor(vp.clientHeight * 0.85));

      switch (e.key) {
        case 'ArrowDown':
          e.preventDefault();
          vp.scrollBy({ top: stepY, behavior: 'auto' });
          break;
        case 'ArrowUp':
          e.preventDefault();
          vp.scrollBy({ top: -stepY, behavior: 'auto' });
          break;
        case 'ArrowRight':
          e.preventDefault();
          if (vp.scrollWidth > vp.clientWidth + 4) {
            vp.scrollBy({ left: stepX, behavior: 'auto' });
          } else {
            onNextPage?.();
          }
          break;
        case 'ArrowLeft':
          e.preventDefault();
          if (vp.scrollWidth > vp.clientWidth + 4) {
            vp.scrollBy({ left: -stepX, behavior: 'auto' });
          } else {
            onPrevPage?.();
          }
          break;
        case 'PageDown':
        case ' ':
          e.preventDefault();
          vp.scrollBy({ top: pageStep, behavior: 'smooth' });
          break;
        case 'PageUp':
          e.preventDefault();
          vp.scrollBy({ top: -pageStep, behavior: 'smooth' });
          break;
        case 'Home':
          e.preventDefault();
          vp.scrollTo({ top: 0, behavior: 'smooth' });
          break;
        case 'End':
          e.preventDefault();
          vp.scrollTo({ top: vp.scrollHeight, behavior: 'smooth' });
          break;
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [viewportRef, active, onPrevPage, onNextPage]);
}
