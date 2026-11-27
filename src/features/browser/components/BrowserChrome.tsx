import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  Info,
  Lock,
  LockOpen,
  RotateCw,
  ShieldAlert,
  WifiOff,
  X,
} from 'lucide-react';
import { getAvatarColor } from '../../../constants/theme';
import {
  browserLoadDestination,
  browserNavigateBack,
  browserNavigateForward,
  browserReload,
  browserSetChromeHeight,
  formatBackendError,
  getAgentStorageStats,
  getBrowserSessionInfo,
} from '../../../lib/tauri/commands';
import {
  onBrowserBlockedUrl,
  onBrowserDownload,
  onBrowserError,
  onBrowserNavState,
  onBrowserProgress,
  onBrowserSessionUpdated,
} from '../../../lib/tauri/events';
import type {
  AgentStorageStats,
  BrowserBlockedUrlEvent,
  BrowserDownloadEvent,
  BrowserErrorEvent,
  BrowserNavStateEvent,
  BrowserSessionInfo,
} from '../../../types';
import { formatBytes, getInitials } from '../../../utils/formatting';

interface BrowserChromeProps {
  agentId: string;
}

const BASE_CHROME_HEIGHT = 60;

export const BrowserChrome: React.FC<BrowserChromeProps> = ({ agentId }) => {
  const [session, setSession] = useState<BrowserSessionInfo | null>(null);
  const [stats, setStats] = useState<AgentStorageStats | null>(null);
  const [navState, setNavState] = useState<BrowserNavStateEvent>({
    agentId,
    url: '',
    title: '',
    canGoBack: false,
    canGoForward: false,
    loading: true,
  });
  const [progress, setProgress] = useState(0);
  const [blockedWarning, setBlockedWarning] = useState<BrowserBlockedUrlEvent | null>(null);
  const [errorInfo, setErrorInfo] = useState<BrowserErrorEvent | null>(null);
  const [downloadNote, setDownloadNote] = useState<BrowserDownloadEvent | null>(null);
  const [showInfo, setShowInfo] = useState(false);

  useEffect(() => {
    let active = true;
    getBrowserSessionInfo(agentId)
      .then((info) => {
        if (active) setSession(info);
      })
      .catch(() => {});

    getAgentStorageStats(agentId)
      .then((s) => {
        if (active) setStats(s);
      })
      .catch(() => {});

    const unlisteners: Array<() => void> = [];
    Promise.all([
      onBrowserNavState((evt) => {
        if (evt.agentId === agentId) {
          setNavState(evt);
          if (evt.loading) setErrorInfo(null);
        }
      }),
      onBrowserProgress((evt) => {
        if (evt.agentId === agentId) {
          setProgress(evt.progress);
        }
      }),
      onBrowserError((evt) => {
        if (evt.agentId === agentId) {
          setErrorInfo(evt);
        }
      }),
      onBrowserBlockedUrl((evt) => {
        if (evt.agentId === agentId) {
          setBlockedWarning(evt);
        }
      }),
      onBrowserDownload((evt) => {
        if (evt.agentId === agentId) {
          setDownloadNote(evt);
        }
      }),
      onBrowserSessionUpdated((info) => {
        if (info.agentId === agentId) {
          setSession(info);
        }
      }),
    ]).then((fns) => {
      if (active) {
        unlisteners.push(...fns);
      } else {
        fns.forEach((fn) => fn());
      }
    });

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, [agentId]);

  useEffect(() => {
    if (showInfo) {
      getAgentStorageStats(agentId).then(setStats).catch(() => {});
    }
  }, [agentId, showInfo]);

  // Dynamically expand or contract the top chrome child WebView so banners,
  // session info drawer, and error overlays never clip or cover content unexpectedly.
  useEffect(() => {
    let targetHeight = BASE_CHROME_HEIGHT;
    if (errorInfo) {
      targetHeight = 1400;
    } else {
      if (blockedWarning) targetHeight += 38;
      if (session?.pendingDestinationUrl) targetHeight += 42;
      if (downloadNote) targetHeight += 34;
      if (showInfo) targetHeight += 172;
    }
    browserSetChromeHeight(agentId, targetHeight).catch(() => {});
  }, [
    agentId,
    blockedWarning,
    downloadNote,
    errorInfo,
    session?.pendingDestinationUrl,
    showInfo,
  ]);

  // Keyboard shortcuts when toolbar has focus
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r') {
        e.preventDefault();
        setErrorInfo(null);
        browserReload(agentId).catch(() => {});
      } else if (e.altKey && e.key === 'ArrowLeft') {
        e.preventDefault();
        browserNavigateBack(agentId).catch(() => {});
      } else if (e.altKey && e.key === 'ArrowRight') {
        e.preventDefault();
        browserNavigateForward(agentId).catch(() => {});
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [agentId]);

  const handleRetry = () => {
    setErrorInfo(null);
    browserReload(agentId).catch((err) => {
      setErrorInfo({
        agentId,
        code: -1,
        description: formatBackendError(err),
        failingUrl: navState.url || session?.categoryHomepageUrl || '',
      });
    });
  };

  const displayUrl = navState.url || session?.categoryHomepageUrl || '';
  let displayHost = session?.categoryHost || 'agent';
  try {
    if (displayUrl) {
      displayHost = new URL(displayUrl).hostname || displayHost;
    }
  } catch {
    // Keep fallback host
  }

  const avatarColor = getAvatarColor(agentId);

  return (
    <div className="browser-chrome-shell">
      <div className="browser-toolbar">
        <div className="browser-nav-group">
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Back (Alt+Left)"
            aria-label="Back"
            disabled={!navState.canGoBack}
            onClick={() => browserNavigateBack(agentId)}
          >
            <ArrowLeft size={16} />
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Forward (Alt+Right)"
            aria-label="Forward"
            disabled={!navState.canGoForward}
            onClick={() => browserNavigateForward(agentId)}
          >
            <ArrowRight size={16} />
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Reload (Ctrl+R)"
            aria-label="Reload"
            onClick={handleRetry}
          >
            <RotateCw size={15} className={navState.loading ? 'spin' : undefined} />
          </button>
        </div>

        <div className="browser-agent-pill">
          {session?.agentAvatarUrl ? (
            <img
              src={session.agentAvatarUrl}
              alt={session.agentName}
              style={{ width: 26, height: 26, borderRadius: 999, objectFit: 'cover' }}
            />
          ) : (
            <div
              style={{
                width: 26,
                height: 26,
                borderRadius: 999,
                backgroundColor: avatarColor.bg,
                color: avatarColor.text,
                border: `1px solid ${avatarColor.border}`,
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                fontSize: 11,
                fontWeight: 800,
                flexShrink: 0,
              }}
            >
              {getInitials(session?.agentName || 'A')}
            </div>
          )}

          <div style={{ minWidth: 0, flex: 1 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <span
                style={{
                  fontSize: 13,
                  fontWeight: 700,
                  whiteSpace: 'nowrap',
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                }}
              >
                {session?.agentName || 'Agent Browser'}
              </span>
              {session && (
                <span className="category-badge" style={{ padding: '1px 7px', fontSize: 10 }}>
                  <span
                    className="category-dot"
                    style={{
                      width: 7,
                      height: 7,
                      backgroundColor: session.categoryColor || '#F97316',
                    }}
                  />
                  {session.categoryName}
                </span>
              )}
              {navState.loading && (
                <span style={{ fontSize: 11, color: '#FB923C', fontWeight: 600 }}>Loading...</span>
              )}
            </div>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 5,
                fontSize: 11,
                color: 'var(--text-secondary)',
                whiteSpace: 'nowrap',
                overflow: 'hidden',
                textOverflow: 'ellipsis',
              }}
            >
              {session?.strictSandbox ? (
                <Lock size={10} color="#FB923C" />
              ) : (
                <LockOpen size={10} color="#A1A1AA" />
              )}
              <span className="mono">{displayHost}</span>
              {navState.title && (
                <span style={{ color: 'var(--text-muted)' }}>— {navState.title}</span>
              )}
            </div>
          </div>
        </div>

        <button
          type="button"
          className="btn btn-ghost btn-icon"
          title="Browser Session Info"
          aria-label="Session Info"
          style={{
            borderColor: showInfo ? 'var(--primary)' : 'var(--border)',
            color: showInfo ? '#FB923C' : 'var(--text-secondary)',
          }}
          onClick={() => setShowInfo((v) => !v)}
        >
          <Info size={16} />
        </button>

        {progress > 0 && progress < 1 && (
          <div className="browser-progress-track">
            <div
              className="browser-progress-fill"
              style={{ width: `${Math.round(progress * 100)}%` }}
            />
          </div>
        )}
      </div>

      {session?.pendingDestinationUrl && (
        <div className="browser-banner info">
          <span>
            Category destination updated to{' '}
            <strong className="mono">{session.pendingDestinationUrl}</strong>. Your current session
            remains preserved.
          </span>
          <button
            type="button"
            className="btn btn-orange"
            style={{ padding: '4px 10px', fontSize: 11 }}
            onClick={() =>
              browserLoadDestination(agentId, session.pendingDestinationUrl!).catch(() => {})
            }
          >
            Load New Destination
          </button>
        </div>
      )}

      {blockedWarning && (
        <div className="browser-banner warning">
          <span style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            <ShieldAlert size={15} />
            {blockedWarning.reason}
          </span>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            style={{ padding: 2 }}
            aria-label="Dismiss warning"
            onClick={() => setBlockedWarning(null)}
          >
            <X size={14} />
          </button>
        </div>
      )}

      {downloadNote && (
        <div className="browser-banner info">
          <span>
            Download {downloadNote.status}: <strong>{downloadNote.fileName}</strong>
            {downloadNote.path ? ` (${downloadNote.path})` : ''}
          </span>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            style={{ padding: 2 }}
            aria-label="Dismiss download notice"
            onClick={() => setDownloadNote(null)}
          >
            <X size={14} />
          </button>
        </div>
      )}

      {showInfo && session && (
        <div className="browser-info-drawer">
          <div>
            <span style={{ color: 'var(--text-muted)' }}>Agent UUID: </span>
            <span className="mono">{session.agentId}</span>
          </div>
          <div>
            <span style={{ color: 'var(--text-muted)' }}>Storage Key: </span>
            <span className="mono">{session.storageKey}</span>
          </div>
          <div style={{ gridColumn: '1 / -1', wordBreak: 'break-all' }}>
            <span style={{ color: 'var(--text-muted)' }}>Isolated Profile Dir: </span>
            <span className="mono">{session.profileDir}</span>
          </div>
          <div>
            <span style={{ color: 'var(--text-muted)' }}>Sandbox Policy: </span>
            <span style={{ color: session.strictSandbox ? '#FB923C' : 'var(--text-secondary)', fontWeight: 700 }}>
              {session.strictSandbox ? 'Strict Agent Sandbox' : 'Open Sandbox (Isolated Storage)'}
            </span>
          </div>
          <div>
            <span style={{ color: 'var(--text-muted)' }}>Engine Isolation: </span>
            <span style={{ color: '#4ade80', fontWeight: 600 }}>
              {session.engineVerified ? 'Verified WebKitGTK Partition' : 'Unverified'}
            </span>
          </div>
          <div>
            <span style={{ color: 'var(--text-muted)' }}>Disk Footprint: </span>
            <span>
              {stats ? `${formatBytes(stats.diskSizeBytes)} (${stats.fileCount} files)` : 'Calculating...'}
            </span>
          </div>
          <div>
            <span style={{ color: 'var(--text-muted)' }}>Allowed Hosts: </span>
            <span className="mono">{session.allowedHosts.join(', ')}</span>
          </div>
        </div>
      )}

      {errorInfo && (
        <div className="browser-error-overlay">
          <div className="state-card" style={{ margin: 0 }}>
            <div
              className="empty-icon-badge"
              style={{ background: 'rgba(245,158,11,0.16)', borderColor: 'rgba(245,158,11,0.4)' }}
            >
              {errorInfo.code === -2 ? (
                <AlertTriangle size={28} color="#F59E0B" />
              ) : (
                <WifiOff size={28} color="#F59E0B" />
              )}
            </div>
            <div>
              <h2 style={{ margin: 0, fontSize: 18 }}>Failed to Load Page</h2>
              <p style={{ margin: '8px 0 0', fontSize: 13, color: 'var(--text-secondary)' }}>
                {errorInfo.description}
              </p>
              {errorInfo.failingUrl && (
                <p className="mono" style={{ margin: '6px 0 0', fontSize: 11, color: 'var(--text-muted)', wordBreak: 'break-all' }}>
                  {errorInfo.failingUrl}
                </p>
              )}
            </div>
            <button type="button" className="btn btn-primary" onClick={handleRetry}>
              <RotateCw size={15} />
              Retry
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
