import { useContext, useEffect, useId, useMemo, useRef, useState, type FormEvent } from "react";
import { z } from "zod";
import {
  normalizeNotificationSender, notificationExceptionLimit, notificationThread, notificationTimePattern, type AccountNotificationPolicy,
} from "../../shared/notification-policy";
import type { Account, RendererMail } from "../../shared/types";
import type { Api } from "../api";
import { readerDate } from "../mail/format";
import { accountLabel } from "../mail-ui";
import { PrivacyContext } from "../ui/Privacy";
import { SearchPicker } from "../ui/SearchPicker";

const timeZones = ["UTC", ...Intl.supportedValuesOf("timeZone").filter(zone => zone !== "UTC")];
const localZone = Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
const modes = { all: "All mail", attention: "Needs attention", off: "Off" } as const;
const threadKey = (thread: AccountNotificationPolicy["threads"][number]) => `${thread.kind}:${thread.id}`;
const senderEmail = z.email().max(254);
type PolicyPatch = Partial<AccountNotificationPolicy>;
type PolicySave = { pending?: PolicyPatch; done: Promise<{ saved: AccountNotificationPolicy } | { failed: PolicyPatch }> };
const policySaves = new WeakMap<Api, Map<string, PolicySave>>();

function queuePolicySave(api: Api, endpoint: string, patch: PolicyPatch) {
  let saves = policySaves.get(api);
  if (!saves) { saves = new Map(); policySaves.set(api, saves); }
  const active = saves.get(endpoint);
  if (active) { active.pending = { ...active.pending, ...patch }; return active.done; }
  const save: PolicySave = { done: Promise.resolve().then(async () => {
    let next = patch;
    try {
      while (true) {
        try {
          const saved = await api<AccountNotificationPolicy>(endpoint, "PATCH", next);
          if (!save.pending) return { saved };
          next = save.pending;
        } catch {
          if (!save.pending) return { failed: next };
          next = { ...next, ...save.pending };
        }
        save.pending = undefined;
      }
    } finally { saves.delete(endpoint); }
  }) };
  saves.set(endpoint, save);
  return save.done;
}

export function AccountNotificationSettings({ accounts, messages, api }: {
  accounts: Account[];
  messages: RendererMail[];
  api: Api;
}) {
  const { on: privacy } = useContext(PrivacyContext);
  const [selected, setSelected] = useState<string>();
  const account = accounts.find(item => item.id === selected) ?? accounts[0];
  return <>
    <h2>Account policies</h2>
    <p className="note">These rules apply to both in-app and system new-mail notices. They do not change your inbox, unread counts, errors or send status.</p>
    {account ? <>
      <div className="settings-group account-notification-policy">
        <label className="settings-row"><span>Account</span>
          <select value={accounts.indexOf(account)} onChange={event => setSelected(accounts[Number(event.target.value)]?.id)}>
            {accounts.map((item, index) => <option value={index} key={item.id}>{accountLabel(item, index, privacy, accounts)}</option>)}
          </select>
        </label>
      </div>
      <AccountPolicyForm key={account.id} accountId={account.id} messages={messages} api={api} />
    </> : <p className="note">Connect an account to set its notification policy.</p>}
  </>;
}

function AccountPolicyForm({ accountId, messages, api }: {
  accountId: string; messages: RendererMail[]; api: Api;
}) {
  const { on: privacy } = useContext(PrivacyContext);
  const endpoint = `/accounts/${encodeURIComponent(accountId)}/notification-policy`;
  const [attempt, setAttempt] = useState(0);
  const [policy, setPolicy] = useState<AccountNotificationPolicy>();
  const [hoursDraft, setHoursDraft] = useState<AccountNotificationPolicy["quietHours"]>(null);
  const [loadError, setLoadError] = useState(false);
  const [saveStatus, setSaveStatus] = useState<"saved" | "error">();
  const [saving, setSaving] = useState(false);
  const latestSave = useRef(0);
  const failedPatch = useRef<PolicyPatch>(null);
  const conversationId = useId();
  const senderId = useId();
  const [sender, setSender] = useState("");
  const [senderError, setSenderError] = useState(false);
  useEffect(() => {
    const abort = new AbortController();
    void (async () => {
      await policySaves.get(api)?.get(endpoint)?.done;
      if (abort.signal.aborted) return;
      try {
        const value = await api<AccountNotificationPolicy>(endpoint, "GET", undefined, abort.signal);
        if (!abort.signal.aborted) setPolicy(value);
      } catch { if (!abort.signal.aborted) setLoadError(true); }
    })();
    return () => abort.abort();
  }, [api, endpoint, attempt]);
  useEffect(() => {
    if (privacy) { setSender(""); setSenderError(false); }
  }, [privacy]);
  const conversations = useMemo(() => {
    const latest = new Map<string, { mail: RendererMail; rule: AccountNotificationPolicy["threads"][number] }>();
    if (!privacy) for (const mail of messages) {
      if (mail.accountId !== accountId) continue;
      const rule = notificationThread(mail);
      if (!rule) continue;
      const key = threadKey(rule);
      const previous = latest.get(key);
      if (!previous || mail.date > previous.mail.date) latest.set(key, { mail, rule });
    }
    const counts = new Map<string, number>();
    return new Map(Array.from(latest, ([key, { mail, rule }]) => {
      const title = mail.subject || "No subject";
      const detail = [mail.sender || mail.address, Number.isFinite(mail.date) ? readerDate(mail.date) : ""].filter(Boolean).join(" · ");
      const label = detail ? `${title} — ${detail}` : title;
      const count = (counts.get(label) ?? 0) + 1;
      counts.set(label, count);
      return [key, { label: count > 1 ? `${label} (${count})` : label, rule }];
    }));
  }, [accountId, messages, privacy]);
  if (!policy) return loadError
    ? <p className="note"><span role="alert">Could not load this account’s notification policy.</span>{" "}
      <button className="button" type="button" onClick={() => { setLoadError(false); setAttempt(value => value + 1); }}>Retry</button></p>
    : <p className="note" role="status">Loading account policy…</p>;
  const save = async (patch: PolicyPatch) => {
    const revision = ++latestSave.current;
    setPolicy({ ...policy, ...patch }); setSaveStatus(undefined); setSaving(true);
    const pending = { ...failedPatch.current, ...patch };
    failedPatch.current = null;
    const result = await queuePolicySave(api, endpoint, pending);
    if (revision !== latestSave.current) return;
    if ("saved" in result) {
      setPolicy(result.saved); setSaveStatus("saved");
    } else {
      failedPatch.current = result.failed; setSaveStatus("error");
    }
    setSaving(false);
  };
  const edit = (value: PolicyPatch) => { void save(value); };
  const quiet = hoursDraft ?? policy.quietHours;
  const hoursError = quiet && (!notificationTimePattern.test(quiet.start) || !notificationTimePattern.test(quiet.end)
    ? "Enter both quiet-hour times." : quiet.start === quiet.end ? "Choose different start and end times." : undefined);
  const editHours = (change: Partial<NonNullable<typeof quiet>>) => {
    if (!quiet) return;
    const next = { ...quiet, ...change };
    if (!notificationTimePattern.test(next.start) || !notificationTimePattern.test(next.end) || next.start === next.end) {
      setHoursDraft(next);
    } else {
      setHoursDraft(null); edit({ quietHours: next });
    }
  };
  const addSender = (event: FormEvent) => {
    event.preventDefault();
    if (policy.senders.length >= notificationExceptionLimit) return;
    const value = normalizeNotificationSender(sender);
    if (!senderEmail.safeParse(value).success) { setSenderError(true); return; }
    if (!policy.senders.includes(value)) edit({ senders: [...policy.senders, value] });
    setSender(""); setSenderError(false);
  };
  const available = [...conversations.values()].filter(({ rule }) => !policy.threads.some(item => threadKey(item) === threadKey(rule)));
  return <div className="settings-group account-notification-policy">
    <label className="settings-row"><span>New-mail policy</span>
      <select aria-label="New-mail policy" value={policy.mode}
        onChange={event => edit({ mode: event.target.value as AccountNotificationPolicy["mode"] })}>
        {Object.entries(modes).map(([id, label]) => <option value={id} key={id}>{label}</option>)}
      </select>
    </label>
    <p className="note">Needs attention alerts for new unread mail in Primary. Off blocks all new-mail alerts for this account, including exceptions.</p>
    <label className="settings-row"><span>Quiet hours</span>
      <input aria-label="Quiet hours" type="checkbox" role="switch" checked={!!quiet}
        onChange={event => { setHoursDraft(null); edit({ quietHours: event.target.checked ? { start: "22:00", end: "07:00", timeZone: localZone } : null }); }} />
    </label>
    {quiet && <>
      <label className="settings-row"><span>From</span><input type="time" required value={quiet.start}
        onChange={event => editHours({ start: event.target.value })} /></label>
      <label className="settings-row"><span>Until</span><input type="time" required value={quiet.end}
        onChange={event => editHours({ end: event.target.value })} /></label>
      <label className="settings-row"><span>Time zone</span>
        <select value={quiet.timeZone} onChange={event => editHours({ timeZone: event.target.value })}>
          {!timeZones.includes(quiet.timeZone) && <option>{quiet.timeZone}</option>}
          {timeZones.map(zone => <option key={zone}>{zone}</option>)}
        </select>
      </label>
      {hoursError && <p className="note" role="alert">{hoursError}</p>}
    </>}
    <details className="settings-help">
      <summary>Sender and conversation exceptions</summary>
      <p className="note">Exceptions bypass quiet hours and Needs attention, but not Off or the global channel switches.</p>
      {privacy ? <p className="note">Turn off Privacy to view or edit exceptions.</p> : <>
        <form className="settings-row" onSubmit={addSender}>
          <label htmlFor={senderId}>Sender address</label>
          <div className="account-policy-sender">
            <input id={senderId} type="text" autoComplete="off" value={sender} maxLength={254} aria-invalid={senderError || undefined}
              disabled={policy.senders.length >= notificationExceptionLimit} onChange={event => { setSender(event.target.value); setSenderError(false); }} />
            <button className="button" type="submit" disabled={!sender.trim() || policy.senders.length >= notificationExceptionLimit}>Add sender</button>
          </div>
        </form>
        {senderError && <p className="note" role="alert">Enter one complete sender email address.</p>}
        {policy.senders.map(address => <div className="settings-row" key={address}>
          <span>{address}</span><button className="button" type="button" aria-label={`Remove sender ${address}`}
            onClick={() => edit({ senders: policy.senders.filter(item => item !== address) })}>Remove</button>
        </div>)}
        <div className="settings-row">
          <label htmlFor={conversationId}>Conversation</label>
          <SearchPicker className="account-policy-picker" inputId={conversationId} placeholder="Search cached conversations…"
            listLabel="Cached conversations" empty="No matching conversations" options={available} limit={100}
            disabled={policy.threads.length >= notificationExceptionLimit}
            optionKey={({ rule }) => threadKey(rule)} searchText={({ label }) => label} optionLabel={({ label }) => label}
            onPick={({ rule }) => edit({ threads: [...policy.threads, rule] })} />
        </div>
        {policy.threads.map((rule, index) => <div className="settings-row" key={threadKey(rule)}>
          <span>{conversations.get(threadKey(rule))?.label ?? `Saved conversation ${index + 1}`}</span>
          <button className="button" type="button" aria-label={`Remove conversation exception ${index + 1}`}
            onClick={() => edit({ threads: policy.threads.filter(item => item !== rule) })}>Remove</button>
        </div>)}
      </>}
    </details>
    {saving && <p className="note" role="status">Saving policy…</p>}
    {saveStatus === "saved" && <p className="note" role="status">Policy saved.</p>}
    {saveStatus === "error" && <div className="settings-row"><span role="alert">Could not save this account’s policy. Your edits are still here.</span>
      <button className="button" type="button" onClick={() => void save({})}>Retry</button></div>}
  </div>;
}
