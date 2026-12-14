import { useId } from "react";
import type { Account } from "../../shared/types";
import type { InboxPreferences, InboxPreferencesChange } from "../inbox-preferences";
import { accountLabel } from "../mail-ui";
import type { SavedViewChoice } from "../saved-views";
import { Dropdown } from "../ui/Dropdown";

export type InboxSettingsProps = {
  value: InboxPreferences;
  onChange: (change: InboxPreferencesChange) => void;
  savedViews: SavedViewChoice[];
  savedViewsStatus: "loading" | "ready" | "error";
};

export function InboxSettings({ value, onChange, savedViews, savedViewsStatus, accounts, privacy }: InboxSettingsProps & {
  accounts: Account[];
  privacy: boolean;
}) {
  const hintId = useId();
  const opening = value.startup.kind === "saved" ? value.startup.id : value.startup.kind;
  const savedOptions = savedViews.filter(view => view.available).map(view => ({ value: view.id, label: view.label }));
  const unavailable = savedViews.find(view => view.id === opening);
  return <>
    <section>
      <h2>Startup</h2>
      <div className="settings-group inbox-opening-view">
        <div className="settings-row">
          <span>Opening view</span>
          <Dropdown label="Opening view" describedBy={hintId} value={opening}
            valueLabel={unavailable ? `${unavailable.label} (unavailable)` :
              savedViewsStatus === "loading" ? "Loading saved view…" : "Unavailable saved view"}
            options={[{ value: "attention", label: "Needs attention" }, { value: "inbox", label: "Inbox" }, { value: "today", label: "Today" }, ...savedOptions]}
            onChange={choice => {
              if (choice === "attention" || choice === "inbox" || choice === "today") onChange(() => ({ startup: { kind: choice } }));
              else if (savedOptions.some(option => option.value === choice)) onChange(() => ({ startup: { kind: "saved", id: choice } }));
            }} />
        </div>
      </div>
      <p className="note" id={hintId}>Applies the next time you open Emc² on this device. If the view is unavailable, Inbox opens instead.</p>
    </section>
    <section>
      <h2>Pinned sidebar views</h2>
      <p className="note">Pin saved views under Mail. Use “Edit pinned views” in the sidebar to move or remove them.</p>
      {savedViewsStatus === "error" && <p className="note" role="status">Saved views could not be loaded. Reopen Inbox settings to try again.</p>}
      {savedViewsStatus === "loading" && <p className="note" role="status">Loading saved views…</p>}
      {savedViewsStatus === "ready" && !savedViews.length && <p className="note">Save a view from the mail toolbar to pin it here.</p>}
      {!!savedViews.length && <div className="settings-group">
        {savedViews.map(view => <label className="settings-row" key={view.id}>
          <span>{view.label}{!view.available && " (unavailable)"}</span>
          <input type="checkbox" checked={value.pinned.includes(view.id)} disabled={!view.available && !value.pinned.includes(view.id)}
            aria-label={`Pin ${view.label} to sidebar`} onChange={event => {
              const checked = event.target.checked;
              onChange(({ pinned }) => ({ pinned: checked ? [...new Set([...pinned, view.id])] : pinned.filter(id => id !== view.id) }));
            }} />
        </label>)}
      </div>}
    </section>
    <section>
      <h2>Unified inbox</h2>
      <p className="note">Choose which accounts appear in Inbox when All accounts is selected. You can still open each account on its own.</p>
      {accounts.length ? <div className="settings-group">
        {accounts.map((account, index) => <label className="settings-row" key={account.id}>
          <span>{accountLabel(account, index, privacy, accounts)}</span>
          <input type="checkbox" checked={!value.excludedAccounts.includes(account.id)} onChange={event => {
            const checked = event.target.checked;
            onChange(({ excludedAccounts }) => ({ excludedAccounts: checked
              ? excludedAccounts.filter(id => id !== account.id) : [...new Set([...excludedAccounts, account.id])] }));
          }} />
        </label>)}
      </div> : <p className="note">Connect an account to include it in the unified inbox.</p>}
    </section>
  </>;
}
