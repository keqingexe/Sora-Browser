import React, { useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Bell, Camera, MapPin, Mic } from 'lucide-react';
import type { PermissionRequestItem } from '../types/browser';

interface PermissionBannerProps {
  request: PermissionRequestItem | null;
  onRespond: (requestId: string, allow: boolean, remember: boolean) => void;
}

const LABELS = {
  camera: { text: 'kameranıza erişmek istiyor', icon: Camera },
  microphone: { text: 'mikrofonunuza erişmek istiyor', icon: Mic },
  geolocation: { text: 'konumunuzu öğrenmek istiyor', icon: MapPin },
  notifications: { text: 'bildirim göndermek istiyor', icon: Bell },
};

export const PermissionBanner: React.FC<PermissionBannerProps> = ({ request, onRespond }) => {
  const [remember, setRemember] = useState(true);

  return (
    <AnimatePresence>
      {request && (
        <motion.div
          key={request.requestId}
          initial={{ opacity: 0, y: -12, scale: 0.97 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -8, scale: 0.97 }}
          transition={{ type: 'spring', stiffness: 380, damping: 32 }}
          className="weasel-glass fixed left-1/2 top-[88px] z-40 w-[340px] -translate-x-1/2 rounded-2xl border border-white/10 p-4 shadow-2xl"
        >
          <div className="flex items-start gap-3">
            <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-xl bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]">
              {React.createElement(LABELS[request.kind].icon, { className: 'h-4 w-4' })}
            </div>
            <div className="min-w-0 flex-1">
              <div className="truncate text-xs font-medium text-[var(--v-text)]">
                {request.origin}
              </div>
              <p className="mt-0.5 text-[11.5px] text-[var(--v-muted)]">
                Bu site {LABELS[request.kind].text}.
              </p>
            </div>
          </div>

          <label className="mt-3 flex cursor-pointer items-center gap-2 text-[11px] text-[var(--v-muted)]">
            <input
              type="checkbox"
              checked={remember}
              onChange={(e) => setRemember(e.target.checked)}
              className="accent-[var(--v-accent-solid)]"
            />
            Bu site için kararımı hatırla
          </label>

          <div className="mt-3.5 flex items-center justify-end gap-2">
            <button
              onClick={() => onRespond(request.requestId, false, remember)}
              className="rounded-lg border border-white/10 bg-white/[0.05] px-3 py-1.5 text-xs text-[var(--v-muted)] transition-colors hover:bg-white/[0.09] hover:text-[var(--v-text)]"
            >
              Engelle
            </button>
            <button
              onClick={() => onRespond(request.requestId, true, remember)}
              className="rounded-lg weasel-accent-gradient px-3 py-1.5 text-xs font-semibold shadow-md shadow-[var(--v-accent-glow)] transition-opacity hover:opacity-90"
            >
              İzin Ver
            </button>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
