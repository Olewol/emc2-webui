import { useState } from "react";
import { inboxTabs, type InboxTab } from "../../shared/inbox-tabs";
import type { RendererMail } from "../../shared/types";
import { Dialog } from "../ui/Dialog";
import { Address, MailPrivacy } from "../ui/Privacy";

/** Move the selected email locally and optionally save a rule for future mail. */
export function MoveToTabDialog({ mail, current, busy, onClose, onMove }: {
  mail: RendererMail;
  current: InboxTab;
  busy: boolean;
  onClose: () => void;
  onMove: (tab: InboxTab | null, future: boolean) => void;
}) {
  const [tab, setTab] = useState<InboxTab | "automatic">(current);
  const [future, setFuture] = useState(false);
  return <Dialog title="Move to tab" onClose={onClose}><MailPrivacy mail={mail}>
    <form className="settings-form" onSubmit={event => {
      event.preventDefault();
      onMove(tab === "automatic" ? null : tab, tab !== "automatic" && future);
    }}>
      <label>Inbox tab
        <select value={tab} onChange={event => {
          const value = event.target.value;
          if (value === "automatic") setTab(value);
          else {
            const next = inboxTabs.find(option => option.id === value);
            if (next) setTab(next.id);
          }
        }}>
          {inboxTabs.map(option => <option key={option.id} value={option.id}>{option.label}</option>)}
          {mail.inboxTabOverride && <option value="automatic">Use sorting rules</option>}
        </select>
      </label>
      {tab !== "automatic" && <label className="settings-checkbox">
        <input type="checkbox" checked={future} onChange={event => setFuture(event.target.checked)} />
        Also move future mail from <Address value={mail.address} />
      </label>}
      {tab !== "automatic" && <p className="note">{future
        ? "Updates the sender’s rule for this account. You can remove it in Sorting and Teach."
        : "Only this email will move. Provider labels and folders won’t change."}</p>}
      <div className="form-actions">
        <button className="button" disabled={busy}>{tab === "automatic" ? "Reset tab" : "Move email"}</button>
      </div>
    </form>
  </MailPrivacy></Dialog>;
}
