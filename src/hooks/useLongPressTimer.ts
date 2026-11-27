import { useCallback, useEffect, useRef, useState } from 'react';
import type React from 'react';

interface UseLongPressOptions {
  durationMs?: number;
  shortClickMaxMs?: number;
  dragCancelThresholdPx?: number;
  onShortClick?: () => void;
  onLongPressComplete: () => void;
}

/**
 * Desktop 3-second long-press interaction hook with:
 * - Animated 0..1 progress state via requestAnimationFrame
 * - Drag-distance cancellation (> 6px movement cancels hold & short click)
 * - Release-after-trigger guard so releasing after 3s never fires onShortClick
 * - Complete timer/RAF cleanup on unmount
 */
export function useLongPressTimer({
  durationMs = 3000,
  shortClickMaxMs = 600,
  dragCancelThresholdPx = 6,
  onShortClick,
  onLongPressComplete,
}: UseLongPressOptions) {
  const [isPressing, setIsPressing] = useState(false);
  const [progress, setProgress] = useState(0);

  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const rafRef = useRef<number | null>(null);
  const startTimeRef = useRef(0);
  const startPosRef = useRef<{ x: number; y: number } | null>(null);
  const triggeredRef = useRef(false);
  const cancelledByMoveRef = useRef(false);
  const pressingRef = useRef(false);

  const cleanup = useCallback(() => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    pressingRef.current = false;
  }, []);

  useEffect(() => cleanup, [cleanup]);

  const cancelHold = useCallback(() => {
    cleanup();
    setIsPressing(false);
    setProgress(0);
  }, [cleanup]);

  const onPointerDown = useCallback(
    (e: React.PointerEvent) => {
      // Only primary mouse button / touch triggers press-hold
      if (e.button !== 0) return;

      cleanup();
      triggeredRef.current = false;
      cancelledByMoveRef.current = false;
      pressingRef.current = true;
      startTimeRef.current = Date.now();
      startPosRef.current = { x: e.clientX, y: e.clientY };

      setIsPressing(true);
      setProgress(0);

      const tick = () => {
        if (!pressingRef.current) return;
        const elapsed = Date.now() - startTimeRef.current;
        const pct = Math.min(1, elapsed / durationMs);
        setProgress(pct);
        if (pct < 1) {
          rafRef.current = requestAnimationFrame(tick);
        }
      };
      rafRef.current = requestAnimationFrame(tick);

      timerRef.current = setTimeout(() => {
        triggeredRef.current = true;
        cleanup();
        setIsPressing(false);
        setProgress(0);
        onLongPressComplete();
      }, durationMs);
    },
    [cleanup, durationMs, onLongPressComplete],
  );

  const onPointerMove = useCallback(
    (e: React.PointerEvent) => {
      if (!pressingRef.current || !startPosRef.current) return;
      const dx = Math.abs(e.clientX - startPosRef.current.x);
      const dy = Math.abs(e.clientY - startPosRef.current.y);
      if (dx > dragCancelThresholdPx || dy > dragCancelThresholdPx) {
        cancelledByMoveRef.current = true;
        cancelHold();
      }
    },
    [cancelHold, dragCancelThresholdPx],
  );

  const onPointerUp = useCallback(
    (e: React.PointerEvent) => {
      if (e.button !== 0) return;
      const wasPressing = pressingRef.current;
      const elapsed = Date.now() - startTimeRef.current;
      cancelHold();

      if (
        wasPressing &&
        !triggeredRef.current &&
        !cancelledByMoveRef.current &&
        elapsed < shortClickMaxMs &&
        onShortClick
      ) {
        onShortClick();
      }
    },
    [cancelHold, onShortClick, shortClickMaxMs],
  );

  const onPointerCancel = useCallback(() => {
    cancelledByMoveRef.current = true;
    cancelHold();
  }, [cancelHold]);

  return {
    isPressing,
    progress,
    handlers: {
      onPointerDown,
      onPointerMove,
      onPointerUp,
      onPointerCancel,
      onPointerLeave: onPointerCancel,
    },
  };
}
