import { useEffect, useState } from "react";
import { KeyRound, Moon, Save, Trash2, X } from "lucide-react";
import {
  defaultBaseUrl,
  defaultModel,
  providerLabel,
  themeLabel,
} from "../appearance";
import type { Provider, Settings, SettingsView, Theme, TokenSource } from "../types";

interface SettingsPanelProps {
  initial: SettingsView;
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onSave: (settings: Settings) => Promise<boolean>;
  onSaveToken: (provider: Provider, token: string, sessionOnly: boolean) => Promise<boolean>;
  onClearToken: (provider: Provider) => Promise<boolean>;
}

const tokenSourceLabels: Record<TokenSource, string> = {
  vault: "Stored in OS credential vault",
  session: "Stored for this session only",
  environment: "Read from the process environment",
  none: "No token configured",
};

export function SettingsPanel({
  initial,
  busy,
  error,
  onClose,
  onSave,
  onSaveToken,
  onClearToken,
}: SettingsPanelProps) {
  const [form, setForm] = useState<Settings>({
    provider: initial.provider,
    model: initial.model,
    base_url: initial.base_url,
    plan_timeout: initial.plan_timeout,
    verification_timeout: initial.verification_timeout,
    command_timeout: initial.command_timeout,
    approval_mode: initial.approval_mode,
    theme: initial.theme,
    dark_mode: initial.dark_mode,
    repository: initial.repository,
  });
  const [token, setToken] = useState("");
  const [sessionOnly, setSessionOnly] = useState(!initial.vault_available);

  useEffect(() => {
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !busy) {
        onClose();
      }
    };
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, [busy, onClose]);

  function update<K extends keyof Settings>(key: K, value: Settings[K]) {
    setForm((current) => ({ ...current, [key]: value }));
  }

  function changeProvider(provider: Provider) {
    setForm((current) => ({
      ...current,
      provider,
      model: defaultModel(provider),
      base_url: defaultBaseUrl(provider),
    }));
  }

  function changeTheme(theme: Theme) {
    setForm((current) => ({
      ...current,
      theme,
      dark_mode: theme === "tokyo_night" ? true : current.dark_mode,
    }));
  }

  const tokenProviderChanged = form.provider !== initial.provider;
  const darkMode = form.theme === "tokyo_night" || form.dark_mode;

  return (
    <div className="settings-backdrop" role="presentation">
      <section className="settings-panel" role="dialog" aria-modal="true" aria-labelledby="settings-title">
        <header className="settings-header">
          <div>
            <p className="section-kicker">Workspace preferences</p>
            <h2 id="settings-title">Settings</h2>
          </div>
          <button className="icon-button" type="button" onClick={onClose} disabled={busy} aria-label="Close settings">
            <X size={18} strokeWidth={1.5} />
          </button>
        </header>

        {error && <div className="settings-error" role="alert">{error}</div>}

        <form
          className="settings-form"
          onSubmit={(event) => {
            event.preventDefault();
            void onSave(form).then((saved) => {
              if (saved) {
                onClose();
              }
            });
          }}
        >
          <fieldset className="settings-section">
            <legend>Model provider</legend>
            <div className="form-row">
              <label className="field">
                <span>Provider</span>
                <select value={form.provider} onChange={(event) => changeProvider(event.target.value as Provider)}>
                  <option value="mistral">Mistral cloud</option>
                  <option value="ollama">Ollama</option>
                  <option value="llama_cpp">llama.cpp</option>
                </select>
              </label>
              <label className="field">
                <span>Model</span>
                <input value={form.model} onChange={(event) => update("model", event.target.value)} required spellCheck={false} />
              </label>
            </div>
            <label className="field">
              <span>Base URL</span>
              <input
                value={form.base_url}
                onChange={(event) => update("base_url", event.target.value)}
                disabled={form.provider === "mistral"}
                placeholder={form.provider === "mistral" ? "Hosted Mistral API" : "http://127.0.0.1:11434"}
                required={form.provider !== "mistral"}
                spellCheck={false}
              />
            </label>
            <p className="field-help">
              {form.provider === "mistral"
                ? "Uses Mistral's hosted API"
                : form.provider === "ollama"
                  ? "Uses Ollama's native /api/chat endpoint"
                  : "Uses llama-server's OpenAI-compatible /v1 endpoint"}
            </p>
          </fieldset>

          <fieldset className="settings-section token-section">
            <legend>Provider token</legend>
            {tokenProviderChanged ? (
              <p className="field-help">Save the provider settings before managing the {providerLabel(form.provider)} token</p>
            ) : initial.provider === "ollama" ? (
              <p className="field-help">Ollama's native local API does not use an API token</p>
            ) : (
              <>
                <div className="token-status">
                  <KeyRound size={16} strokeWidth={1.5} />
                  <span>{tokenSourceLabels[initial.token_source]}</span>
                </div>
                <label className="field">
                  <span>New token for {providerLabel(initial.provider)}</span>
                  <input
                    type="password"
                    value={token}
                    onChange={(event) => setToken(event.target.value)}
                    disabled={tokenProviderChanged}
                    autoComplete="new-password"
                    spellCheck={false}
                  />
                </label>
                <label className="checkbox-field">
                  <input
                    type="checkbox"
                    checked={sessionOnly}
                    onChange={(event) => setSessionOnly(event.target.checked)}
                    disabled={tokenProviderChanged}
                  />
                  <span>Session only</span>
                </label>
                <p className="field-help">
                  {sessionOnly
                    ? "Keep the token in memory until Cattle Swarm closes"
                    : initial.vault_available
                      ? "Save in the operating system credential vault"
                      : "The OS credential vault is unavailable; choose session only"}
                </p>
                {initial.vault_error && <p className="vault-error">{initial.vault_error}</p>}
                <div className="button-row">
                  <button
                    className="button secondary"
                    type="button"
                    disabled={busy || tokenProviderChanged || !token}
                    onClick={() => void onSaveToken(initial.provider, token, sessionOnly).then((saved) => {
                      if (saved) {
                        setToken("");
                      }
                    })}
                  >
                    <KeyRound size={16} strokeWidth={1.5} />
                    Save token
                  </button>
                  <button
                    className="button secondary danger"
                    type="button"
                    disabled={busy || tokenProviderChanged || !initial.has_token}
                    onClick={() => void onClearToken(initial.provider)}
                  >
                    <Trash2 size={16} strokeWidth={1.5} />
                    Clear token
                  </button>
                </div>
              </>
            )}
            <p className="security-note">Saved tokens are never returned to this panel or written to run history</p>
          </fieldset>

          <fieldset className="settings-section">
            <legend>Run defaults</legend>
            <label className="field">
              <span>Default repository</span>
              <input value={form.repository} onChange={(event) => update("repository", event.target.value)} placeholder="/path/to/project" spellCheck={false} />
            </label>
            <label className="field">
              <span>Tool approvals</span>
              <select value={form.approval_mode} onChange={(event) => update("approval_mode", event.target.value as Settings["approval_mode"])}>
                <option value="ask">Ask each time</option>
                <option value="auto">Automatic for trusted repos</option>
              </select>
            </label>
            <div className="settings-number-grid">
              <label className="field">
                <span>Plan timeout (seconds)</span>
                <input type="number" min={1} max={3600} value={form.plan_timeout} onChange={(event) => update("plan_timeout", Number(event.target.value))} required />
              </label>
              <label className="field">
                <span>Verification timeout (seconds)</span>
                <input type="number" min={1} max={3600} value={form.verification_timeout} onChange={(event) => update("verification_timeout", Number(event.target.value))} required />
              </label>
              <label className="field">
                <span>Command timeout (seconds)</span>
                <input type="number" min={1} max={600} value={form.command_timeout} onChange={(event) => update("command_timeout", Number(event.target.value))} required />
              </label>
            </div>
          </fieldset>

          <fieldset className="settings-section">
            <legend>Appearance</legend>
            <div className="form-row">
              <label className="field">
                <span>Theme</span>
                <select value={form.theme} onChange={(event) => changeTheme(event.target.value as Theme)}>
                  <option value="highland">Highland</option>
                  <option value="tokyo_night">Tokyo Night</option>
                  <option value="catppuccin">Catppuccin</option>
                </select>
              </label>
              <label className="checkbox-field appearance-toggle">
                <input
                  type="checkbox"
                  checked={darkMode}
                  disabled={form.theme === "tokyo_night"}
                  onChange={(event) => update("dark_mode", event.target.checked)}
                />
                <Moon size={16} strokeWidth={1.5} />
                <span>Dark mode</span>
              </label>
            </div>
            <p className="field-help">
              {themeLabel(form.theme, darkMode)}
              {form.theme === "catppuccin" ? "; toggle dark mode to switch Latte and Mocha" : ""}
              {form.theme === "tokyo_night" ? "; this theme is always dark" : ""}
            </p>
          </fieldset>

          <footer className="settings-actions">
            <button className="button secondary" type="button" onClick={onClose} disabled={busy}>Cancel</button>
            <button className="button primary" type="submit" disabled={busy}>
              <Save size={16} strokeWidth={1.5} />
              {busy ? "Saving…" : "Save settings"}
            </button>
          </footer>
        </form>
      </section>
    </div>
  );
}
