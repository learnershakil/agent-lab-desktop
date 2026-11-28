import React, { useEffect, useState } from 'react';
import {
  Activity,
  Image as ImageIcon,
  Keyboard,
  RefreshCw,
  Shield,
  X,
} from 'lucide-react';
import defaultIconUrl from '../../../assets/icon.png';
import {
  formatBackendError,
  getEngineDiagnostics,
  pickImageFilePath,
} from '../../../lib/tauri/commands';
import type { AppSettings, EngineDiagnostics, UpdateSettingsInput } from '../../../types';

interface SettingsModalProps {
  visible: boolean;
  settings: AppSettings;
  agentCount: number;
  onClose: () => void;
  onSaveSettings: (input: UpdateSettingsInput) => Promise<void>;
  onClearAllSessions: () => Promise<void>;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  visible,
  settings,
  agentCount,
  onClose,
  onSaveSettings,
  onClearAllSessions,
}) => {
  if (!visible) return null;

  return (
    <SettingsForm
      settings={settings}
      agentCount={agentCount}
      onClose={onClose}
      onSaveSettings={onSaveSettings}
      onClearAllSessions={onClearAllSessions}
    />
  );
};

const SettingsForm: React.FC<Omit<SettingsModalProps, 'visible'>> = ({
  settings,
  agentCount,
  onClose,
  onSaveSettings,
  onClearAllSessions,
}) => {
  const [strictSandbox, setStrictSandbox] = useState(settings.strictSandbox);
  const [iconSourcePath, setIconSourcePath] = useState<string | undefined>(undefined);
  const [diagnostics, setDiagnostics] = useState<EngineDiagnostics | null>(null);
  const [confirmClearAll, setConfirmClearAll] = useState(false);
  const [clearingAll, setClearingAll] = useState(false);
  const [clearedSuccess, setClearedSuccess] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    getEngineDiagnostics()
      .then((diag) => {
        if (active) setDiagnostics(diag);
      })
      .catch(() => {
        // Non-fatal diagnostics fetch
      });
    return () => {
      active = false;
    };
  }, []);

  const handlePickIcon = async () => {
    try {
      const picked = await pickImageFilePath('Select Custom App Icon');
      if (picked) {
        setIconSourcePath(picked);
      }
    } catch (err) {
      setError(formatBackendError(err));
    }
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      setSaving(true);
      setError(null);
      await onSaveSettings({
        strictSandbox,
        appIconSourcePath: iconSourcePath,
      });
      onClose();
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setSaving(false);
    }
  };

  const handleClearAll = async () => {
    try {
      setClearingAll(true);
      setError(null);
      await onClearAllSessions();
      setConfirmClearAll(false);
      setClearedSuccess(true);
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setClearingAll(false);
    }
  };

  const iconCleared = iconSourcePath === '';
  const previewSrc = !iconCleared && settings.appIconUrl ? settings.appIconUrl : defaultIconUrl;

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Application Settings">
      <div className="modal-panel wide">
        <div className="modal-header">
          <div>
            <h2 className="modal-title">Agents Lab Settings</h2>
            <p className="modal-subtitle">
              Global sandbox policy, branding, session maintenance, and engine diagnostics.
            </p>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Close Settings"
            onClick={onClose}
            style={{ color: '#FFFFFF', borderColor: 'rgba(255,255,255,0.2)' }}
          >
            <X size={18} />
          </button>
        </div>

        <form onSubmit={handleSave} className="modal-body">
          <div className="field-group">
            <span className="field-label">Application Icon</span>
            <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
              <img src={previewSrc} alt="Agents Lab Icon" className="brand-icon" />
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
                <button type="button" className="btn btn-secondary" onClick={handlePickIcon}>
                  <ImageIcon size={14} color="#FB923C" />
                  Select Image
                </button>
                {(settings.appIconUrl || (iconSourcePath && iconSourcePath !== '')) && !iconCleared && (
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => setIconSourcePath('')}
                  >
                    Reset to Default
                  </button>
                )}
                {iconSourcePath && iconSourcePath !== '' && (
                  <span className="mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                    {iconSourcePath.split('/').pop()}
                  </span>
                )}
              </div>
            </div>
          </div>

          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 16,
              padding: 14,
              borderRadius: 12,
              background: 'var(--surface-elevated)',
              border: '1px solid var(--border)',
            }}
          >
            <div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontWeight: 700, fontSize: 14 }}>
                <Shield size={16} color="#FB923C" />
                Strict Agent Sandbox
              </div>
              <p style={{ margin: '4px 0 0', fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.45 }}>
                Restricts top-level navigation to each agent&apos;s category website and configured
                trusted authentication domains. Per-agent storage isolation always stays active.
              </p>
            </div>
            <input
              type="checkbox"
              aria-label="Strict Agent Sandbox"
              checked={strictSandbox}
              onChange={(e) => setStrictSandbox(e.target.checked)}
              style={{ width: 20, height: 20, accentColor: '#F97316', cursor: 'pointer', flexShrink: 0 }}
            />
          </div>

          {agentCount > 0 && (
            <div
              style={{
                padding: 14,
                borderRadius: 12,
                background: 'var(--surface-elevated)',
                border: '1px solid var(--border)',
                display: 'flex',
                flexDirection: 'column',
                gap: 10,
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
                <div>
                  <strong style={{ fontSize: 13 }}>Clear All Browser Sessions</strong>
                  <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                    Wipes cookies, localStorage, IndexedDB, and caches for all {agentCount} agent(s)
                    while preserving agents, categories, and ordering.
                  </div>
                </div>
                {!confirmClearAll && (
                  <button
                    type="button"
                    className="btn btn-warning"
                    disabled={clearingAll}
                    onClick={() => setConfirmClearAll(true)}
                  >
                    <RefreshCw size={14} />
                    Clear All Data
                  </button>
                )}
              </div>

              {confirmClearAll && (
                <div className="inline-warning" style={{ justifyContent: 'space-between' }}>
                  <span>Confirm clearing all {agentCount} active browser partitions?</span>
                  <div style={{ display: 'flex', gap: 8 }}>
                    <button
                      type="button"
                      className="btn btn-ghost"
                      style={{ padding: '5px 10px', fontSize: 12 }}
                      onClick={() => setConfirmClearAll(false)}
                      disabled={clearingAll}
                    >
                      Cancel
                    </button>
                    <button
                      type="button"
                      className="btn btn-danger-solid"
                      style={{ padding: '5px 10px', fontSize: 12 }}
                      onClick={handleClearAll}
                      disabled={clearingAll}
                    >
                      {clearingAll ? 'Clearing...' : 'Confirm Clear All'}
                    </button>
                  </div>
                </div>
              )}

              {clearedSuccess && (
                <div className="inline-success">All agent browser sessions were cleared cleanly.</div>
              )}
            </div>
          )}

          {diagnostics && (
            <div
              style={{
                padding: 14,
                borderRadius: 12,
                background: 'var(--bg)',
                border: '1px solid var(--border)',
                fontSize: 12,
                display: 'flex',
                flexDirection: 'column',
                gap: 6,
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontWeight: 700, color: '#FB923C' }}>
                <Activity size={14} />
                Browser Engine &amp; Storage Diagnostics
              </div>
              <div>
                <span style={{ color: 'var(--text-muted)' }}>Engine: </span>
                <span>{diagnostics.engineName} ({diagnostics.engineVersion})</span>
              </div>
              <div>
                <span style={{ color: 'var(--text-muted)' }}>Isolation: </span>
                <span>{diagnostics.isolationMechanism}</span>
              </div>
              <div className="mono" style={{ fontSize: 11, color: 'var(--text-secondary)', wordBreak: 'break-all' }}>
                <span style={{ color: 'var(--text-muted)' }}>Profiles Root: </span>
                {diagnostics.profilesRootDir}
              </div>
              <div className="mono" style={{ fontSize: 11, color: 'var(--text-secondary)', wordBreak: 'break-all' }}>
                <span style={{ color: 'var(--text-muted)' }}>SQLite Metadata: </span>
                {diagnostics.databasePath}
              </div>
              <div>
                <span style={{ color: 'var(--text-muted)' }}>Media Pipeline: </span>
                <span style={{ color: diagnostics.mediaPlaybackEnabled ? '#4ade80' : '#fbbf24' }}>
                  {diagnostics.mediaPlaybackEnabled
                    ? 'HTML5 Audio/Video Active (GStreamer OK)'
                    : diagnostics.mediaStatusNote || 'HTML5 Media Guarded'}
                </span>
              </div>
              <div>
                <span style={{ color: 'var(--text-muted)' }}>Open Live Agent WebViews: </span>
                <span>{diagnostics.openAgentCount}</span>
              </div>
            </div>
          )}

          <div
            style={{
              padding: '10px 14px',
              borderRadius: 12,
              background: 'var(--bg)',
              border: '1px solid var(--border)',
              fontSize: 11,
              color: 'var(--text-secondary)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              flexWrap: 'wrap',
              gap: 8,
            }}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontWeight: 700, color: 'var(--text)' }}>
              <Keyboard size={13} color="#FB923C" />
              Shortcuts
            </span>
            <span className="mono">Ctrl+N New Agent</span>
            <span className="mono">Ctrl+, Settings</span>
            <span className="mono">Ctrl+R Reload Agent</span>
            <span className="mono">Alt+Left / Right History</span>
          </div>

          {error && <div className="inline-error">{error}</div>}

          <div className="modal-footer" style={{ padding: '8px 0 0', borderTop: 'none' }}>
            <button type="button" className="btn btn-ghost" onClick={onClose} disabled={saving}>
              Cancel
            </button>
            <button type="submit" className="btn btn-primary" disabled={saving}>
              {saving ? 'Saving...' : 'Save Settings'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
