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
import { getAgentStorageStats } from '../../../lib/tauri/commands';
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
  session: BrowserSessionInfo;
  navState: BrowserNavStateEvent;
  progress: number;
  blockedWarning: BrowserBlockedUrlEvent | null;
  errorInfo: BrowserErrorEvent | null;
  downloadNote: BrowserDownloadEvent | null;
  hostSlotRef: React.RefObject<HTMLDivElement | null>;
  onBack: () => void;
  onForward: () => void;
  onReload: () => void;
  onOpenHome: () => void;
  onLoadDestination: (url: string) => void;
  onDismissBlocked: () => void;
  onDismissDownload: () => void;
}

export const BrowserChrome: React.FC<BrowserChromeProps> = ({
  session,
  navState,
  progress,
  blockedWarning,
  errorInfo,
  downloadNote,
  hostSlotRef,
  onBack,
  onForward,
  onReload,
  onOpenHome,
  onLoadDestination,
  onDismissBlocked,
  onDismissDownload,
}) => {
  const [stats, setStats] = useState<AgentStorageStats | null>(null);
  const [showInfo, setShowInfo] = useState(false);

  useEffect(() => {
    let active = true;
    if (showInfo) {
      getAgentStorageStats(session.agentId)
        .then((s) => {
          if (active) setStats(s);
        })
        .catch(() => {});
    }
    return () => {
      active = false;
    };
  }, [session.agentId, showInfo]);

  const activeStats = stats?.storageKey === session.storageKey ? stats : null;

  const displayUrl = navState.url || session.categoryHomepageUrl;
  let displayHost = session.categoryHost || 'agent';
  try {
    if (displayUrl) {
      displayHost = new URL(displayUrl).hostname || displayHost;
    }
  } catch {
    // Keep fallback host
  }

  const avatarColor = getAvatarColor(session.agentId);

  return (
    <div className="integrated-browser-pane" data-testid={`browser-pane-${session.agentId}`}>
      <div className="browser-toolbar">
        <div className="browser-nav-group">
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Back (Alt+Left)"
            aria-label="Back"
            disabled={!navState.canGoBack}
            onClick={onBack}
          >
            <ArrowLeft size={16} />
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Forward (Alt+Right)"
            aria-label="Forward"
            disabled={!navState.canGoForward}
            onClick={onForward}
          >
            <ArrowRight size={16} />
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            title="Reload (Ctrl+R)"
            aria-label="Reload"
            onClick={onReload}
          >
            <RotateCw size={15} className={navState.loading ? 'spin' : undefined} />
          </button>
        </div>

        <div className="browser-agent-pill">
          {session.agentAvatarUrl ? (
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
              {getInitials(session.agentName)}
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
                {session.agentName}
              </span>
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
              {session.strictSandbox ? (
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

        {blockedWarning && (
          <div
            className="blocked-pill"
            title={blockedWarning.reason}
            role="status"
          >
            <ShieldAlert size={13} />
            <span className="mono">{blockedWarning.host}</span>
            <button
              type="button"
              className="btn btn-ghost btn-icon"
              style={{ padding: 2 }}
              aria-label="Dismiss warning"
              onClick={onDismissBlocked}
            >
              <X size={12} />
            </button>
          </div>
        )}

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

      {session.pendingDestinationUrl && (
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
            onClick={() => onLoadDestination(session.pendingDestinationUrl!)}
          >
            Load New Destination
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
            onClick={onDismissDownload}
          >
            <X size={14} />
          </button>
        </div>
      )}

      {showInfo && (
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
            <span
              style={{
                color: session.strictSandbox ? '#FB923C' : 'var(--text-secondary)',
                fontWeight: 700,
              }}
            >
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
              {activeStats
                ? `${formatBytes(activeStats.diskSizeBytes)} (${activeStats.fileCount} files)`
                : 'Calculating...'}
            </span>
          </div>
          <div>
            <span style={{ color: 'var(--text-muted)' }}>Allowed Hosts: </span>
            <span className="mono">{session.allowedHosts.join(', ')}</span>
          </div>
        </div>
      )}

      <div ref={hostSlotRef} className="browser-host-slot">
        {errorInfo ? (
          <div className="browser-error-overlay">
            <div className="state-card" style={{ margin: 0 }}>
              <div
                className="empty-icon-badge"
                style={{
                  background: 'rgba(245,158,11,0.16)',
                  borderColor: 'rgba(245,158,11,0.4)',
                }}
              >
                {errorInfo.code === -2 ? (
                  <AlertTriangle size={28} color="#F59E0B" />
                ) : (
                  <WifiOff size={28} color="#F59E0B" />
                )}
              </div>
              <div>
                <h2 style={{ margin: 0, fontSize: 18 }}>
                  {errorInfo.code === -3 ? 'Renderer Process Interrupted' : 'Failed to Load Page'}
                </h2>
                <p style={{ margin: '8px 0 0', fontSize: 13, color: 'var(--text-secondary)' }}>
                  {errorInfo.description}
                </p>
                {errorInfo.failingUrl && (
                  <p
                    className="mono"
                    style={{
                      margin: '6px 0 0',
                      fontSize: 11,
                      color: 'var(--text-muted)',
                      wordBreak: 'break-all',
                    }}
                  >
                    {errorInfo.failingUrl}
                  </p>
                )}
              </div>
              <div style={{ display: 'flex', gap: 10 }}>
                <button type="button" className="btn btn-primary" onClick={onReload}>
                  <RotateCw size={15} />
                  Retry
                </button>
                <button type="button" className="btn btn-secondary" onClick={onOpenHome}>
                  Open Homepage
                </button>
              </div>
            </div>
          </div>
        ) : (
          <div className="browser-host-placeholder" aria-hidden="true">
            {navState.loading && (
              <span style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                Loading {displayHost}...
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
