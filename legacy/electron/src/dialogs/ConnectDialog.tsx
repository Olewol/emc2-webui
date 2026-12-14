import { Notice, useFeedbackState } from "../ui/Toasts";
import { useContext, useRef, useState, type InputHTMLAttributes } from "react";
import { appPasswordHelp, providerNames, type Provider } from "../../shared/types";
import { imapPresets } from "../../shared/imap-presets";
import { credentialStorageFooter } from "../shell/CredentialFallbackNotice";
import { ProviderIcon } from "../mail/Avatar";
import { Dialog } from "../ui/Dialog";
import { PrivacyContext } from "../ui/Privacy";
import { ArrowRight } from "../ui/icons";
import { startGoogleSignIn, startMicrosoftSignIn, type Api } from "../api";

type ImapProvider = Exclude<Provider, "gmail" | "microsoft">;
type SignInPage = "gmail" | "microsoft";
type SelectionPage = "address" | "choose" | SignInPage;
type Selection = { page: SelectionPage; email: string };
export type AccountSetup = Selection | { page: "credentials"; email: string; provider: ImapProvider; back: SelectionPage };

const providerDomains = new Map<string, keyof typeof imapPresets | "microsoft">([
  ["gmail.com", "gmail-imap"], ["googlemail.com", "gmail-imap"],
  ["icloud.com", "icloud"], ["me.com", "icloud"], ["mac.com", "icloud"],
  ["fastmail.com", "fastmail"], ["fastmail.fm", "fastmail"],
  ["yahoo.com", "yahoo"], ["ymail.com", "yahoo"],
  ["outlook.com", "microsoft"], ["hotmail.com", "microsoft"], ["live.com", "microsoft"], ["msn.com", "microsoft"],
]);

function useConnectionEmail(email: string) {
  const { on: privacy } = useContext(PrivacyContext);
  const [value, setValue] = useState(email);
  const [focused, setFocused] = useState(false);
  const hidden = privacy && !focused && !!value;
  const address = value.trim();
  return {
    field: {
      name: "email",
      type: "email",
      autoComplete: privacy ? "off" : "username",
      required: !hidden,
      value: hidden ? "" : value,
      "data-private-field": privacy || undefined,
      placeholder: hidden ? "Hidden. Focus to edit." : undefined,
      onFocus: () => setFocused(true),
      onBlur: () => setFocused(false),
      onChange: (event) => setValue(event.currentTarget.value),
    } satisfies InputHTMLAttributes<HTMLInputElement> & { "data-private-field"?: boolean },
    value: address,
    validate: (setError: (message: string) => void) => {
      if (!hidden) return true;
      const input = document.createElement("input");
      input.type = "email";
      input.required = true;
      input.value = address;
      if (input.validity.valid) return true;
      setError("Enter a valid email address.");
      return false;
    },
  };
}

function AddressForm({ email, googleConfigured, microsoftSignInAvailable, onStep }: {
  email: string;
  googleConfigured: boolean;
  microsoftSignInAvailable: boolean;
  onStep: (step: AccountSetup) => void;
}) {
  const address = useConnectionEmail(email);
  const [error, setError] = useFeedbackState();
  return (
    <form className="settings-form" onSubmit={(event) => {
      event.preventDefault();
      if (!address.validate(setError)) return;
      const email = address.value;
      const at = email.indexOf("@");
      const provider = at > 0 ? providerDomains.get(email.slice(at + 1).toLowerCase()) : undefined;
      if (provider === "gmail-imap" && googleConfigured) onStep({ page: "gmail", email });
      else if (provider === "microsoft" && microsoftSignInAvailable) onStep({ page: "microsoft", email });
      else if (provider && provider !== "microsoft") onStep({ page: "credentials", email, provider, back: "address" });
      else onStep({ page: "choose", email });
    }}>
      <p className="dialog-copy">Enter your email address to find the right setup for your account.</p>
      <label>
        Email
        <input {...address.field} />
      </label>
      {error && <Notice text={error} />}
      <div className="form-actions">
        <button className="link" type="button" onClick={() => onStep({ page: "choose", email: address.value })}>Choose provider</button>
        <button className="button">Continue</button>
      </div>
    </form>
  );
}

function ProviderChoices({ api, googleConfigured, googleSignInOnDesktopOnly, microsoftConfigured, busy, only, onChoose }: {
  api: Api;
  googleConfigured: boolean;
  googleSignInOnDesktopOnly?: true;
  microsoftConfigured?: boolean;
  busy: boolean;
  only?: SignInPage;
  onChoose: (provider: ImapProvider) => void;
}) {
  const [googleError, setGoogleError] = useState("");
  const [microsoftError, setMicrosoftError] = useState("");
  const [starting, setStarting] = useState<"google" | "microsoft" | null>(null);
  const google = async () => {
    setGoogleError("");
    setStarting("google");
    try { await startGoogleSignIn(api); }
    catch (error) { setGoogleError(error instanceof Error ? error.message : "Google sign-in could not start. Try again."); }
    finally { setStarting(null); }
  };
  const microsoft = async () => {
    setMicrosoftError("");
    setStarting("microsoft");
    try { await startMicrosoftSignIn(api); }
    catch (error) { setMicrosoftError(error instanceof Error ? error.message : "Microsoft sign-in could not start. Try again."); }
    finally { setStarting(null); }
  };
  return (
    <>
      {only !== "microsoft" && googleConfigured && (
        <div className="provider-row">
          <ProviderIcon provider="gmail" />
          <strong>Gmail</strong>
          <span>Gmail and Workspace</span>
          {googleSignInOnDesktopOnly ? <span>Google sign-in is available on the desktop.</span> : busy ? <span>Wait for the current action</span> : (
            <button className="action" disabled={starting !== null} onClick={() => void google()}>
              Continue with Google <ArrowRight color="currentColor" size={11} />
            </button>
          )}
        </div>
      )}
      {googleConfigured && googleError && <Notice text={googleError} />}
      {only !== "gmail" && microsoftConfigured && (
        <div className="provider-row">
          <ProviderIcon provider="microsoft" />
          <strong>Outlook / Microsoft 365</strong>
          <span>Delegated OAuth</span>
          {googleSignInOnDesktopOnly ? <span>Microsoft sign-in is available on the desktop.</span> : busy ? <span>Wait for the current action</span> : (
            <button className="action" disabled={starting !== null} onClick={() => void microsoft()}>
              Continue with Microsoft <ArrowRight color="currentColor" size={11} />
            </button>
          )}
        </div>
      )}
      {microsoftConfigured && microsoftError && <Notice text={microsoftError} />}
      {(only === "microsoft" ? [] : only === "gmail" ? ["gmail-imap"] as const : ["gmail-imap", "icloud", "fastmail", "yahoo", "imap"] as const).map((provider) => (
        <div key={provider} className="provider-row">
          <ProviderIcon provider={provider} />
          <strong>{provider === "gmail-imap" ? "Gmail / Workspace" : providerNames[provider]}</strong>
          <span>{provider === "imap" ? "TLS IMAP and SMTP" : "Email and app password"}</span>
          <button className="action" disabled={busy} onClick={() => onChoose(provider)}>
            {provider === "gmail-imap" ? "Use app password" : provider === "imap" ? "Enter server settings" : "Connect"} <ArrowRight color="currentColor" size={11} />
          </button>
        </div>
      ))}
    </>
  );
}

export function AccountSetupDialog({ setup, api, googleConfigured, googleSignInOnDesktopOnly, microsoftConfigured, busy, onStep, onClose, onConnect, restoreFocusTo }: {
  setup: AccountSetup;
  api: Api;
  googleConfigured: boolean;
  googleSignInOnDesktopOnly?: true;
  microsoftConfigured?: boolean;
  busy: boolean;
  onStep: (step: AccountSetup) => void;
  onClose: () => void;
  onConnect: (input: unknown) => Promise<void>;
  restoreFocusTo?: HTMLElement | null;
}) {
  const { page, email } = setup;
  const oauthAllowed = !googleSignInOnDesktopOnly;
  const microsoftSignInAvailable = oauthAllowed && !!microsoftConfigured;
  if (page === "credentials") return (
    <Dialog title={`Connect ${providerNames[setup.provider]}`} onClose={onClose} focusKey={page} restoreFocusTo={restoreFocusTo}>
      <ConnectionForm provider={setup.provider} email={email} googleConfigured={googleConfigured && oauthAllowed} busy={busy} onConnect={onConnect}
        onBack={(address) => onStep({ page: setup.back, email: address })} />
    </Dialog>
  );
  const credentials = (provider: ImapProvider) => onStep({ page: "credentials", email, provider, back: page });
  return (
    <Dialog title="Connect account" onClose={onClose} focusKey={page} restoreFocusTo={restoreFocusTo}>
      {page === "address" ? (
        <AddressForm email={email} googleConfigured={googleConfigured} microsoftSignInAvailable={microsoftSignInAvailable} onStep={onStep} />
      ) : (
        <>
          <p className="dialog-copy">{page === "gmail"
            ? googleConfigured && oauthAllowed
              ? "This looks like a Gmail address. Sign in with Google in your browser, or use a Google app password."
              : "This looks like a Gmail address. Use a Google app password to connect."
            : page === "microsoft"
              ? "This looks like an Outlook address. Sign in with Microsoft in your browser."
              : "Choose your email provider, or enter your IMAP and SMTP server settings."}</p>
          <ProviderChoices key={page} api={api} googleConfigured={googleConfigured} googleSignInOnDesktopOnly={googleSignInOnDesktopOnly}
            microsoftConfigured={microsoftConfigured} busy={busy} only={page === "choose" ? undefined : page} onChoose={credentials} />
          <div className="form-actions provider-actions">
            <button className="button" type="button" onClick={() => onStep({ page: "address", email })}>Back</button>
          </div>
        </>
      )}
    </Dialog>
  );
}

function ConnectionForm({
  provider,
  email,
  googleConfigured,
  busy,
  onConnect,
  onBack,
}: {
  provider: ImapProvider;
  email: string;
  googleConfigured: boolean;
  busy: boolean;
  onConnect: (input: unknown) => Promise<void>;
  onBack: (email: string) => void;
}) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useFeedbackState();
  const address = useConnectionEmail(email);
  const submitting = useRef(false);
  const unavailable = busy || pending;
  const preset = provider === "imap" ? undefined : imapPresets[provider];
  return (
      <form
        className="settings-form"
        onSubmit={async (e) => {
          e.preventDefault();
          if (busy || submitting.current || !address.validate(setError)) return;
          const data = new FormData(e.currentTarget);
          submitting.current = true;
          setPending(true);
          setError("");
          try {
            await onConnect({
              provider,
              email: address.value,
              password: data.get("password"),
              ...(provider === "imap"
                ? {
                    username: data.get("username") || undefined,
                    imapHost: data.get("imapHost"),
                    smtpHost: data.get("smtpHost"),
                    imapPort: Number(data.get("imapPort")),
                    smtpPort: Number(data.get("smtpPort")),
                  }
                : {}),
            });
          } catch (error) {
            setError(error instanceof Error ? error.message : "Connection failed. Check your details and try again.");
          } finally {
            submitting.current = false;
            setPending(false);
          }
        }}
      >
        <p className="dialog-copy">
          {provider === "imap"
            ? "Connect using TLS IMAP and SMTP. Server settings come from your email provider."
            : provider === "gmail-imap"
              ? `For Gmail and Google Workspace, use a 16-letter Google app password, not your regular password. App passwords require 2-Step Verification and depend on account and admin policy. ${googleConfigured ? "If unavailable, go back to sign in with Google or contact your administrator." : "If unavailable, contact your administrator."}`
              : "Generate an app password in your provider account settings. Do not use your regular password."}
        </p>
        {appPasswordHelp[provider] && (
          <a className="link" href={appPasswordHelp[provider]} target="_blank" rel="noopener noreferrer">How to create an app password</a>
        )}
        <label>
          Email
          <input {...address.field} />
        </label>
        {preset && <p className="note">IMAP {preset.imapHost}:{preset.imapPort} · SMTP {preset.smtpHost}:{preset.smtpPort}</p>}
        <label>
          {provider === "imap" ? "Password" : "App password"}
          <input name="password" type="password" autoComplete="off" required />
        </label>
        {provider === "imap" && (
          <>
            <label>
              IMAP username (if different)
              <input name="username" />
            </label>
            <div className="field-grid">
              <label>
                IMAP host
                <input
                  name="imapHost"
                  placeholder="imap.example.com"
                  required
                />
              </label>
              <label>
                Port
                <input
                  name="imapPort"
                  type="number"
                  min={1}
                  max={65535}
                  defaultValue={993}
                  required
                />
              </label>
              <label>
                SMTP host
                <input
                  name="smtpHost"
                  placeholder="smtp.example.com"
                  required
                />
              </label>
              <label>
                Port
                <select name="smtpPort" defaultValue={465}>
                  <option value={465}>465 · TLS</option>
                  <option value={587}>587 · STARTTLS</option>
                </select>
              </label>
            </div>
          </>
        )}
        {pending && <p role="status">You can close this dialog while the connection is checked.</p>}
        {error && <Notice text={error} />}
        <div className="form-actions">
          <span>{credentialStorageFooter(globalThis.window?.desktop?.credentialFallback)}</span>
          <button className="button" type="button" disabled={unavailable} onClick={() => onBack(address.value)}>Back</button>
          <button className="button" disabled={unavailable}>
            {pending ? "Checking connection" : busy ? "Wait for the current action" : "Connect"}
          </button>
        </div>
      </form>
  );
}
