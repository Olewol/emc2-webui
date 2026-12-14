import { Notice, useFeedbackState } from "../ui/Toasts";
import { useContext, useEffect, useState } from "react";
import type { PhoneAccessStatus } from "../../shared/phone-access";
import type { Api } from "../api";
import { PhonePairingSettings } from "./PhonePairingSettings";
import { PrivacyContext } from "../ui/Privacy";

export function PhoneAccessSettings({ api, desktop = false, onCopied }: { api: Api; desktop?: boolean; onCopied: (message: string) => void }) {
  const { on: privacy } = useContext(PrivacyContext);
  const [status, setStatus] = useState<PhoneAccessStatus>();
  const [busy, setBusy] = useState(true);
  const [error, setError] = useFeedbackState();
  useEffect(() => {
    if (!desktop) { setBusy(false); return; }
    let active = true;
    void api<PhoneAccessStatus>("/phone-access").then((value) => { if (active) setStatus(value); })
      .catch(() => { if (active) setError("Could not check phone access. Refresh to try again."); })
      .finally(() => { if (active) setBusy(false); });
    return () => { active = false; };
  }, [api]);
  const update = async (action?: "enable" | "disable") => {
    if (busy) return;
    if (action && !confirm(action === "enable"
      ? "Create a private Tailscale HTTPS route on this host? Your phone needs Tailscale. Connect it from Settings and save a passkey."
      : "Disable this host's Emc² phone route and lock its phone session?")) return;
    setBusy(true);
    setError("");
    try {
      setStatus(await api<PhoneAccessStatus>(`/phone-access${action ? `/${action}` : ""}`, action ? "POST" : "GET", action ? { confirm: true } : undefined));
    } catch {
      // Discard a previously verified address when the host cannot confirm it.
      setStatus(undefined);
      setError("Phone access could not be confirmed. Refresh to check its status on the host.");
    } finally { setBusy(false); }
  };
  if (!desktop) {
    return <section>
      <h2>Private browser access</h2>
      <p className="note">You are already using Emc² in a browser. Open this same address on your phone while both devices are on Tailscale and sign in with your passphrase — no pairing needed.</p>
      <p className="note">Phone pairing (QR/passkey) is only for opening the desktop app's inbox from a phone.</p>
    </section>;
  }
  return <><section aria-busy={busy}>
    <h2>Private browser access</h2>
    {desktop && <p className="note">Open this desktop inbox and its saved drafts from a paired phone. Keep Emc² running; quitting makes the inbox unavailable until you reopen it.</p>}
    <details className="settings-help"><summary>Connection help</summary><ol className="note">
      <li>Keep {desktop ? "Emc² on this computer" : "the browser host"} running and connect both devices to Tailscale.</li>
      <li>Enable phone access here, then choose Connect phone.</li>
      <li>Scan the QR from another screen, or open the setup link on your phone.</li>
      <li>Compare the code, approve here and save the passkey on your phone.</li>
      <li>Open invitations within two minutes, then approve and save the passkey within ten minutes.</li>
    </ol></details>
    <div className="settings-group">
    <p className="settings-row" role="status">{busy ? "Checking phone access…" : status?.message}</p>
    {error && <Notice text={error} />}
    {status?.url && status.state === "ready" && !busy &&
      <div className="settings-row"><div><strong>Private HTTPS address</strong><p>{privacy ? "Address hidden while Privacy is on." : <a href={status.url} target="_blank" rel="noreferrer">{status.url}</a>}</p></div>
        {!privacy && <button type="button" className="button" onClick={() => {
          void navigator.clipboard.writeText(status.url!).then(() => onCopied("Phone address copied."))
            .catch(() => setError("Could not copy the address. Select it and copy manually."));
        }}>Copy URL</button>}
      </div>}
    <div className="settings-row">
      <button type="button" className="button" disabled={busy} onClick={() => void update()}>Refresh</button>
      {status?.supported && status.canManage && <button type="button" className="button" disabled={busy || (!status.hasRoute && status.state !== "off")}
        onClick={() => void update(status.hasRoute ? "disable" : "enable")}>
        {status.hasRoute ? "Disable phone access" : "Enable phone access"}
      </button>}
    </div>
    </div>
    {status?.supported && !status.canManage && !busy && <p className="note">Manage this route from Settings on the host.</p>}
  </section>
  {status?.supported && status.canManage && <PhonePairingSettings api={api} canPair={status.state === "ready"} />}
  </>;
}
