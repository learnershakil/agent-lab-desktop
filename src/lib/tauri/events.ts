import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  BrowserBlockedUrlEvent,
  BrowserDownloadEvent,
  BrowserErrorEvent,
  BrowserNavStateEvent,
  BrowserProgressEvent,
  BrowserSessionInfo,
  WorkspaceSessionsSnapshot,
} from '../../types';

export function onOpenWindowsChanged(
  handler: (snapshot: WorkspaceSessionsSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<WorkspaceSessionsSnapshot>('agents:open-windows-changed', (e) =>
    handler(e.payload),
  );
}

export function onBrowserNavState(
  handler: (payload: BrowserNavStateEvent) => void,
): Promise<UnlistenFn> {
  return listen<BrowserNavStateEvent>('browser:nav-state', (e) => handler(e.payload));
}

export function onBrowserProgress(
  handler: (payload: BrowserProgressEvent) => void,
): Promise<UnlistenFn> {
  return listen<BrowserProgressEvent>('browser:progress', (e) => handler(e.payload));
}

export function onBrowserError(
  handler: (payload: BrowserErrorEvent) => void,
): Promise<UnlistenFn> {
  return listen<BrowserErrorEvent>('browser:error', (e) => handler(e.payload));
}

export function onBrowserBlockedUrl(
  handler: (payload: BrowserBlockedUrlEvent) => void,
): Promise<UnlistenFn> {
  return listen<BrowserBlockedUrlEvent>('browser:blocked-url', (e) => handler(e.payload));
}

export function onBrowserDownload(
  handler: (payload: BrowserDownloadEvent) => void,
): Promise<UnlistenFn> {
  return listen<BrowserDownloadEvent>('browser:download', (e) => handler(e.payload));
}

export function onBrowserSessionUpdated(
  handler: (payload: BrowserSessionInfo) => void,
): Promise<UnlistenFn> {
  return listen<BrowserSessionInfo>('browser:session-updated', (e) => handler(e.payload));
}
