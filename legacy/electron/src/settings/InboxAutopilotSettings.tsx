import { inboxAutopilotDefaults, inboxAutopilotTabs, type InboxAutopilotSettings as Settings, type InboxAutopilotTab } from "../../shared/inbox-autopilot";
import { tabName } from "../mail/format";

export function InboxAutopilotSettings({ value, busy, onSave }: {
  value: Settings;
  busy: boolean;
  onSave: (value: Settings) => void;
}) {
  const save = (enabled: boolean) => onSave({
    enabled,
    tabs: enabled && !value.tabs.length ? [...inboxAutopilotDefaults.tabs] : value.tabs,
  });
  const toggleTab = (tab: InboxAutopilotTab, enabled: boolean) => {
    const tabs = enabled ? [...value.tabs, tab] : value.tabs.filter((current) => current !== tab);
    onSave({ enabled: value.enabled && tabs.length > 0, tabs: [...new Set(tabs)] });
  };
  return <div aria-labelledby="inbox-autopilot-heading">
    <h2 id="inbox-autopilot-heading">Inbox autopilot</h2>
    <div className="settings-group">
      <label className="settings-row">
        <span>Handle low-value mail automatically</span>
        <input type="checkbox" role="switch" checked={value.enabled} disabled={busy} onChange={(event) => save(event.target.checked)} />
      </label>
      <p className="note">
        Uses AI sorting when configured, otherwise local sorting. Only new lowest-relevance mail in the selected categories is marked handled.
        Primary, important, pinned and security mail, senders with rules, and correspondents never change. Handled mail stays in the provider Inbox and can return from Handled.
      </p>
      <p className="note">Categories autopilot may handle</p>
      {inboxAutopilotTabs.map((tab) => <label className="settings-row" key={tab}>
        <span>{tabName(tab)}</span>
        <input type="checkbox" checked={value.tabs.includes(tab)} disabled={busy || !value.enabled || value.tabs.length === 1 && value.tabs[0] === tab} onChange={(event) => toggleTab(tab, event.target.checked)} />
      </label>)}
    </div>
  </div>;
}
