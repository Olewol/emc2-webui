import assert from "node:assert/strict";
import { test } from "node:test";
import { renderToStaticMarkup } from "react-dom/server";
import { defaultReminderAt, reminderDate } from "../shared/reply-reminders";
import type { ReplyReminder } from "../shared/reply-reminders";
import { WaitingView } from "./mail/ReplyReminders";
import { PrivacyContext } from "./ui/Privacy";
import type { Mail } from "../shared/types";

test("weekday defaults preserve the configured local time and roll Saturday and Sunday to Monday", () => {
  const friday = new Date(2026, 2, 6, 23, 59);
  const defaults = { time: "14:30", weekdaysOnly: true };
  assert.equal(defaultReminderAt(friday.getTime(), defaults), new Date(2026, 2, 9, 14, 30).getTime());
  assert.equal(defaultReminderAt(friday.getTime(), { ...defaults, weekdaysOnly: false }), new Date(2026, 2, 7, 14, 30).getTime());
  assert.equal(reminderDate(new Date(2026, 2, 8, 11, 45), true).getTime(), new Date(2026, 2, 9, 11, 45).getTime());
});

test("Waiting distinguishes outstanding, due, and cleared reminders without claiming full coverage", () => {
  const item: ReplyReminder = { id: "one", subject: "Review request", source: { id: "sent", accountId: "imap", date: 1 }, dueAt: 4000 };
  const render = (now: number, reminders = [item]) => renderToStaticMarkup(
    <WaitingView reminders={reminders} messages={[]} accounts={[]} loaded now={now} onEdit={() => {}} onOpen={() => {}} />,
  );
  assert.match(render(3999), /Waiting for a reply/);
  assert.doesNotMatch(render(3999), /No reply found/);
  assert.match(render(4000), /Due · No reply found/);
  assert.match(render(4000), /No thread or Message-ID evidence/);
  assert.match(render(4000), /<time dateTime="1970-01-01T00:00:04.000Z">/i);
  assert.doesNotMatch(render(4000), /<time[^>]*>[^<]*\d{1,2}:\d{2}:\d{2}[^<]*<\/time>/);
  assert.match(render(4000), /class="button"[^>]*>[^]*Edit reminder<\/button>/);
  const cleared = render(4000, [{ ...item, reply: { id: "reply", date: 3, address: "team@example.test" } }]);
  assert.match(cleared, /No outstanding reminders/);
  assert.match(cleared, /Cleared by a reply from team@example.test/);
  assert.match(cleared, /class="button"[^>]*>[^]*Clear history entry<\/button>/);
  assert.doesNotMatch(cleared, /Due · No reply found/);
});

test("Waiting redacts names from the cached Sent message's recipients", () => {
  const source: Mail = {
    id: "sent", accountId: "imap", remoteId: "sent", date: 1, direction: "sent", sender: "Sender",
    address: "sender@example.test", to: "Lavender Finch <client@example.test>", subject: "Review for Lavender Finch",
    preview: "", body: "", unread: false, category: "important", relevance: 2, reason: "", archived: false, snoozedUntil: null,
  };
  const item: ReplyReminder = { id: "one", subject: source.subject, source, dueAt: 4000 };
  const output = renderToStaticMarkup(<PrivacyContext.Provider value={{ on: true, revealed: new Set(), toggle() {} }}>
    <WaitingView reminders={[item]} messages={[source]} accounts={[]} loaded now={4000} onEdit={() => {}} onOpen={() => {}} />
  </PrivacyContext.Provider>);
  assert.match(output, /Review for/);
  assert.doesNotMatch(output, /Lavender|Finch/);
});
