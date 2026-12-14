import { useId, useState } from "react";
import { jevProviders, type JevProvider } from "../../shared/types";
import type { Api, Perform } from "../api";
import { Segmented } from "../ui/Segmented";
import { Address } from "../ui/Privacy";
import { Check } from "../ui/icons";

function StoredValue({ value, present }: { value?: string; present: boolean }) {
  return present ? (
    <p className="stored">
      <Check color="currentColor" size={11} />
      Saved · {value ? <Address value={value} /> : "••••••••••••"}
    </p>
  ) : (
    <p className="stored none">Not saved yet</p>
  );
}
export function ConfigurationForm({
  api,
  perform,
  busy,
  googleConfigured,
  googleClientId,
  jevConfigured,
  jevProvider,
}: {
  api: Api;
  perform: Perform;
  busy: boolean;
  googleConfigured: boolean;
  googleClientId: string | null;
  jevConfigured: boolean;
  jevProvider: JevProvider;
}) {
  const providerId = useId();
  const [provider, setProvider] = useState(jevProvider);
  return (
    <form
      className="settings-form"
      onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        const data = new FormData(form);
        void perform(async () => {
          await api("/config", "POST", {
            googleClientId: data.get("googleClientId") || undefined,
            googleClientSecret: data.get("googleClientSecret") || undefined,
            jevApiKey: data.get("jevApiKey") || undefined,
            jevProvider: provider,
          });
          form.reset();
        }, "Connection settings saved.");
      }}
    >
      <label>
        Google OAuth client ID
        <input
          name="googleClientId"
          autoComplete="off"
          placeholder={
            googleClientId
              ? "Leave blank to keep the saved ID"
              : "Client ID from Google Cloud"
          }
        />
      </label>
      <StoredValue present={!!googleClientId} value={googleClientId ?? undefined} />
      <label>
        Google OAuth client secret
        <input
          name="googleClientSecret"
          type="password"
          autoComplete="new-password"
          placeholder={
            googleConfigured
              ? "Leave blank to keep the saved secret"
              : "Client secret from Google Cloud"
          }
        />
      </label>
      <StoredValue present={googleConfigured} />
      <div className="settings-provider-choice">
        <span id={providerId}>Decision model provider</span>
        <Segmented labelledBy={providerId} value={provider} disabled={() => busy} onChange={setProvider}
          choices={(Object.keys(jevProviders) as JevProvider[]).map((id) => ({ id, label: jevProviders[id].name }))} />
      </div>
      <label>
        {jevProviders[provider].name} API key
        <input
          name="jevApiKey"
          type="password"
          autoComplete="new-password"
          placeholder={
            jevConfigured && provider === jevProvider
              ? "Leave blank to keep the saved key"
              : jevProviders[provider].console
          }
        />
      </label>
      {jevConfigured && provider !== jevProvider
        ? <p className="stored">Changing providers clears the saved key.</p>
        : <StoredValue present={jevConfigured} />}
      <div className="form-actions">
        <span>Stored on this computer.</span>
        <button className="button" disabled={busy}>
          Save settings
        </button>
      </div>
    </form>
  );
}

export function MicrosoftConfigurationForm({
  api,
  perform,
  busy,
  microsoftConfigured = false,
  microsoftClientId = null,
  microsoftTenantId = null,
}: {
  api: Api;
  perform: Perform;
  busy: boolean;
  microsoftConfigured?: boolean;
  microsoftClientId?: string | null;
  microsoftTenantId?: string | null;
}) {
  return (
    <form
      className="settings-form"
      onSubmit={(e) => {
        e.preventDefault();
        const form = e.currentTarget;
        const data = new FormData(form);
        void perform(async () => {
          await api("/config", "POST", {
            microsoftClientId: data.get("microsoftClientId") || undefined,
            microsoftClientSecret: data.get("microsoftClientSecret") || undefined,
            microsoftTenantId: data.get("microsoftTenantId") || undefined,
          });
          form.reset();
        }, "Microsoft connection settings saved.");
      }}
    >
      <label>
        Microsoft OAuth client ID
        <input
          name="microsoftClientId"
          autoComplete="off"
          placeholder={
            microsoftClientId
              ? "Leave blank to keep the saved ID"
              : "Application (client) ID from Microsoft Entra"
          }
        />
      </label>
      <StoredValue present={!!microsoftClientId} value={microsoftClientId ?? undefined} />
      <label>
        Microsoft OAuth client secret (optional)
        <input
          name="microsoftClientSecret"
          type="password"
          autoComplete="new-password"
          placeholder={
            microsoftConfigured
              ? "Leave blank to keep current secret or PKCE-only setup"
              : "Optional for public desktop clients using PKCE"
          }
        />
      </label>
      <label>
        Microsoft tenant (optional)
        <input
          name="microsoftTenantId"
          autoComplete="off"
          placeholder={
            microsoftTenantId
              ? "Leave blank to keep the saved tenant"
              : "common (personal and work), organizations, consumers, or tenant ID"
          }
        />
      </label>
      <StoredValue present={!!microsoftTenantId} value={microsoftTenantId ?? undefined} />
      <div className="form-actions">
        <span>Stored on this computer.</span>
        <button className="button" disabled={busy}>
          Save Microsoft settings
        </button>
      </div>
    </form>
  );
}
