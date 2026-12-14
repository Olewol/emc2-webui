export type ReplyReminderPreferences = { time: string; weekdaysOnly: boolean };
export const replyReminderDefaults: ReplyReminderPreferences = { time: "09:00", weekdaysOnly: false };

export type ReplyReminderAnchor = {
  accountId: string;
  id: string;
  date: number;
  messageId?: string;
  threadId?: string;
  inReplyTo?: string;
  references?: string[];
};

export type ReplyReminder = {
  id: string;
  source: ReplyReminderAnchor;
  subject: string;
  dueAt: number;
  reply?: { id: string; date: number; address: string };
};

export function reminderDate(date: Date, weekdaysOnly: boolean): Date {
  const result = new Date(date);
  if (weekdaysOnly && (result.getDay() === 0 || result.getDay() === 6)) {
    result.setDate(result.getDate() + (result.getDay() === 6 ? 2 : 1));
  }
  return result;
}

export function defaultReminderAt(after: number, preferences: ReplyReminderPreferences): number {
  const date = new Date(after);
  const [hours, minutes] = preferences.time.split(":").map(Number);
  date.setDate(date.getDate() + 1);
  date.setHours(hours, minutes, 0, 0);
  return reminderDate(date, preferences.weekdaysOnly).getTime();
}
