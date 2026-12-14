import type { Mail } from "./types.js";

export const notificationModes = ["all", "attention", "off"] as const;
export type AccountNotificationPolicy = {
  mode: typeof notificationModes[number];
  quietHours: { start: string; end: string; timeZone: string } | null;
  senders: string[];
  threads: { kind: "provider" | "message"; id: string }[];
};
export const defaultNotificationPolicy: AccountNotificationPolicy = { mode: "all", quietHours: null, senders: [], threads: [] };
export const notificationExceptionLimit = 50;
export const notificationTimePattern = /^([01][0-9]|2[0-3]):[0-5][0-9]$/;
export const notificationThreadIdPattern = /^[^\s\u0000-\u001f\u007f]{1,998}$/;
export const normalizeNotificationSender = (address: string) => address.trim().toLowerCase();

export function notificationZoneSupported(timeZone: string): boolean {
  if (!timeZone || /^[+-]/.test(timeZone)) return false;
  try { new Intl.DateTimeFormat("en", { timeZone }); return true; }
  catch { return false; }
}

type ThreadMail = Pick<Mail, "threadId" | "messageId" | "inReplyTo" | "references">;
type ThreadException = AccountNotificationPolicy["threads"][number];
export function notificationThread(mail: ThreadMail): ThreadException | undefined {
  if (mail.threadId && notificationThreadIdPattern.test(mail.threadId)) return { kind: "provider", id: mail.threadId };
  const id = mail.references?.[0] || mail.inReplyTo || mail.messageId;
  return id && notificationThreadIdPattern.test(id) ? { kind: "message", id } : undefined;
}
export function matchesNotificationThread(mail: ThreadMail, thread: ThreadException): boolean {
  return thread.kind === "provider" ? thread.id === mail.threadId
    : thread.id === mail.messageId || thread.id === mail.inReplyTo || !!mail.references?.includes(thread.id);
}

export function isNotificationQuiet(hours: NonNullable<AccountNotificationPolicy["quietHours"]>, now: number): boolean {
  const parts = new Intl.DateTimeFormat("en-GB", {
    timeZone: hours.timeZone, hour: "2-digit", minute: "2-digit", hourCycle: "h23",
  }).formatToParts(now);
  const time = `${parts.find(({ type }) => type === "hour")!.value}:${parts.find(({ type }) => type === "minute")!.value}`;
  return hours.start < hours.end ? time >= hours.start && time < hours.end
    : hours.start > hours.end && (time >= hours.start || time < hours.end);
}

export function notificationEligibility(policy: AccountNotificationPolicy, now: number) {
  if (policy.mode === "off") return () => false;
  const quiet = policy.quietHours !== null && isNotificationQuiet(policy.quietHours, now);
  const senders = new Set(policy.senders);
  return (mail: Pick<Mail, "address"> & ThreadMail, needsAttention: () => boolean) =>
    senders.has(normalizeNotificationSender(mail.address)) || policy.threads.some(thread => matchesNotificationThread(mail, thread)) ||
    (!quiet && (policy.mode === "all" || needsAttention()));
}
