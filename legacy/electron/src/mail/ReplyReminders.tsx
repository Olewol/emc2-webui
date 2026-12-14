import { useContext, useEffect, useId, useState } from "react";
import { defaultReminderAt, reminderDate, type ReplyReminder, type ReplyReminderPreferences } from "../../shared/reply-reminders";
import type { Account, RendererMail } from "../../shared/types";
import type { Api } from "../api";
import { localScheduleTime } from "../compose/ScheduleTime";
import { Dialog } from "../ui/Dialog";
import { MailPrivacy, PrivacyContext, Redact } from "../ui/Privacy";
import { ArrowRight, Bell, Check, Clock, Reply, Trash } from "../ui/icons";
import { EmptyState } from "../ui/EmptyState";
import { shortMailDate } from "./format";

export const reminderFor = (mail: RendererMail, reminders: ReplyReminder[]) => reminders.find(({ source }) =>
  mail.accountId === source.accountId && (mail.id === source.id || (mail.messageId && mail.messageId === source.messageId)));

function reminderSource(item: ReplyReminder, messages: RendererMail[]) {
  return messages.find(mail => mail.direction === "sent" && reminderFor(mail, [item]));
}

function ReminderSubject({ subject, source }: { subject?: string; source?: RendererMail }) {
  const { on } = useContext(PrivacyContext);
  if (!subject) return "(No subject)";
  if (source) return <MailPrivacy mail={source}><Redact text={subject} /></MailPrivacy>;
  return on ? <span className="address veiled locked" style={{ width: "8ch" }} role="img" aria-label="Hidden subject" /> : subject;
}

export function useReminderClock(reminders: ReplyReminder[] | undefined) {
  const [, tick] = useState(0);
  const now = Date.now();
  const next = (reminders ?? []).reduce((at, item) => !item.reply && item.dueAt > now ? Math.min(at, item.dueAt) : at, Infinity);
  useEffect(() => {
    if (!Number.isFinite(next)) return;
    const timer = setTimeout(() => tick(value => value + 1), Math.min(Math.max(0, next - Date.now()), 2 ** 31 - 1));
    return () => clearTimeout(timer);
  }, [next, now]);
  return now;
}

export function ReminderTime({ at, after, preferences, onChange }: {
  at: number; after: number; preferences: ReplyReminderPreferences; onChange: (at: number) => void;
}) {
  return <label>No-reply reminder date and time
    <input type="datetime-local" required min={localScheduleTime(after + 60000)}
      max={localScheduleTime(after + 366 * 86400000)} value={localScheduleTime(at)}
      onChange={event => {
        const date = new Date(event.currentTarget.value);
        if (Number.isFinite(date.getTime())) onChange(reminderDate(date, preferences.weekdaysOnly).getTime());
      }} />
  </label>;
}

function coverage(item: ReplyReminder, account?: Account) {
  if (account?.syncStatus) return "Sync is in progress or queued; newer replies may not be here yet.";
  if (account?.error || account?.syncFailure || account?.syncWarning) return "Sync is incomplete; newer replies may not be here yet.";
  if (!item.source.messageId && !item.source.threadId) return "No thread or Message-ID evidence is available to match a reply.";
  if (!item.source.threadId) return "Only Message-ID links in synced mail are checked. Mailbox coverage may be incomplete.";
  return "Only synced mail is checked. Mailbox coverage may be incomplete.";
}

export function ReminderStatus({ item, account, now }: { item: ReplyReminder; account?: Account; now: number }) {
  const at = item.reply?.date ?? item.dueAt;
  return <div className="reply-reminder-status">
    <p><span className={item.reply || item.dueAt > now ? undefined : "reply-reminder-due"}>
      {item.reply ? <>Cleared by a reply from <Redact text={item.reply.address} /></> :
        item.dueAt <= now ? "Due · No reply found" : "Waiting for a reply"}
    </span><span aria-hidden="true"> · </span><time dateTime={new Date(at).toISOString()}>{shortMailDate(at, now, true)}</time></p>
    {!item.reply && <p className="note">{coverage(item, account)}</p>}
  </div>;
}

export function WaitingView({ reminders, messages, accounts, loaded, now, onEdit, onOpen }: {
  reminders: ReplyReminder[]; messages: RendererMail[]; accounts: Account[]; loaded: boolean; now: number;
  onEdit: (item: ReplyReminder) => void; onOpen: (id: string) => void;
}) {
  const ordered = [...reminders].sort((a, b) => a.dueAt - b.dueAt);
  const waiting = ordered.filter(item => !item.reply);
  const cleared = ordered.filter(item => item.reply).sort((a, b) => b.reply!.date - a.reply!.date);
  const render = (item: ReplyReminder) => {
    const source = reminderSource(item, messages);
    return <li key={item.id} className="row card reply-reminder-row">
      <span className="reply-reminder-mark">{item.reply ? <Check size={16} /> : <Bell size={16} />}</span>
      <div className="row-text">
        <span className="row-line"><strong><ReminderSubject subject={item.subject} source={source} /></strong></span>
        <ReminderStatus item={item} account={accounts.find(account => account.id === item.source.accountId)} now={now} />
      </div>
      <div className="reply-reminder-actions">
        {source && <button className="button" type="button" onClick={() => onOpen(source.id)}><ArrowRight size={14} />Open Sent</button>}
        {item.reply && messages.some(mail => mail.id === item.reply!.id) && <button className="button" type="button" onClick={() => onOpen(item.reply!.id)}><Reply size={14} />Open reply</button>}
        <button className="button" type="button" onClick={() => onEdit(item)}>
          {item.reply ? <><Trash size={14} />Clear history entry</> : <><Clock size={14} />Edit reminder</>}
        </button>
      </div>
    </li>;
  };
  return <section className="reply-reminder-list" aria-label="No-reply reminders">
    <header><h1>Waiting</h1><p>Follow up on sent conversations.</p></header>
    {!loaded ? <p>Loading reminders…</p> : <>
      {waiting.length ? <ul aria-label="Outstanding reminders">{waiting.map(render)}</ul> :
        <EmptyState compact icon={<Bell size={17} />} title="No outstanding reminders" body="Add one in Compose or Sent." />}
      {!!cleared.length && <><h2>Cleared by a reply</h2><ul aria-label="Cleared reminders">{cleared.map(render)}</ul></>}
    </>}
  </section>;
}

export function ReplyReminderDialog({ item, mail, messages, preferences, now, account, api, onClose, onChanged }: {
  item?: ReplyReminder; mail?: RendererMail; messages: RendererMail[]; preferences: ReplyReminderPreferences; now: number; account?: Account;
  api: Api; onClose: () => void; onChanged: () => Promise<unknown>;
}) {
  const [at, setAt] = useState(() => item && item.dueAt > now ? item.dueAt : defaultReminderAt(now, preferences));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const path = item ? `/reply-reminders/${item.id}` : `/reply-reminders/sent/${encodeURIComponent(mail!.id)}`;
  async function change(remove: boolean) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await api(path, remove ? "DELETE" : item ? "PATCH" : "PUT", remove ? undefined : { at });
    } catch {
      setError("The reminder change could not be confirmed. Try again.");
      setBusy(false);
      return;
    }
    await onChanged().catch(() => {});
    onClose();
  }
  return <Dialog title="Remind me if no reply" onClose={() => { if (!busy) onClose(); }}>
    <form className="settings-form reply-reminder-editor" onSubmit={event => { event.preventDefault(); void change(false); }}>
      <p><strong><ReminderSubject subject={item?.subject ?? mail?.subject}
        source={mail ?? (item && reminderSource(item, messages))} /></strong></p>
      {item && <ReminderStatus item={item} account={account} now={now} />}
      {!item?.reply && <ReminderTime at={at} after={now} preferences={preferences} onChange={setAt} />}
      {error && <p role="alert">{error}</p>}
      <div className="reply-reminder-actions">
        {!item?.reply && <button className="button primary-button" type="submit" disabled={busy}>Save reminder</button>}
        {item && <button className="button" type="button" disabled={busy} onClick={() => void change(true)}>{item.reply ? "Clear history entry" : "Cancel reminder"}</button>}
      </div>
    </form>
  </Dialog>;
}

export function ReplyReminderSettings({ value, onSave, busy }: {
  value: ReplyReminderPreferences; onSave: (value: ReplyReminderPreferences) => Promise<unknown>; busy: boolean;
}) {
  const id = useId();
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value.time, value.weekdaysOnly]);
  return <form onSubmit={event => { event.preventDefault(); void onSave(draft); }}>
    <h3 className="settings-group-label" id={id}>No-reply reminders</h3>
    <div className="settings-group" aria-labelledby={id}>
      <label className="settings-row"><span>Default reminder time</span><input type="time" required
        value={draft.time} disabled={busy} onChange={event => setDraft({ ...draft, time: event.currentTarget.value })} /></label>
      <label className="settings-row"><span>Weekdays only</span><input type="checkbox" checked={draft.weekdaysOnly}
        disabled={busy} onChange={event => setDraft({ ...draft, weekdaysOnly: event.currentTarget.checked })} /></label>
      <div className="settings-row"><button type="submit" disabled={busy || (draft.time === value.time && draft.weekdaysOnly === value.weekdaysOnly)}>Save reminder defaults</button></div>
    </div>
    <p className="note">New reminders start on the next day at this time. With weekdays only, weekend dates move to Monday. Saved reminders do not change.</p>
  </form>;
}
