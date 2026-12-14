import { inboxTab, inboxTabs, primaryReasons, protectCorrespondent, type InboxTab } from "./inbox-tabs.js";
import { type RuleMail, type RuleMatch } from "./rules.js";
import type { Mail, Rule } from "./types.js";

// Primary is never automated: it is where uncertain or personal mail belongs.
export const inboxAutopilotTabs = ["social", "promotions", "newsletters", "transactions", "updates"] as const;
export type InboxAutopilotTab = (typeof inboxAutopilotTabs)[number];
export type InboxAutopilotSettings = {
  enabled: boolean;
  tabs: InboxAutopilotTab[];
};
export const inboxAutopilotDefaults: InboxAutopilotSettings = {
  enabled: false,
  tabs: ["newsletters", "promotions"],
};
const labels = new Map<InboxTab, string>(inboxTabs.map((tab) => [tab.id, tab.label]));

type AutopilotMail = RuleMail & Pick<Mail,
  "accountId" | "address" | "sender" | "subject" | "preview" | "labelIds" |
  "category" | "relevance" | "reason" | "direction" | "archived" | "unread" | "pinned" | "handled"
>;

/**
 * Decide whether one newly arrived inbox message may leave the inbox locally.
 * The result is deliberately conservative: only low-relevance automated mail in
 * an explicitly enabled tab qualifies. Explicit Teach/assistant rules are a
 * sorting preference, not permission to hide that sender forever, so they opt
 * the sender out until the user handles or unhandles individual mail.
 */
export function inboxAutopilotAction(
  mail: AutopilotMail,
  rules: (RuleMatch & Pick<Rule, "category">)[],
  known: Map<string, Set<string>>,
  settings: InboxAutopilotSettings,
): { tab: InboxAutopilotTab; reason: string } | null {
  if (!settings.enabled || mail.direction === "sent" || mail.archived || !mail.unread || mail.pinned || mail.handled) return null;
  if (mail.category !== "other" || mail.relevance !== 1 || primaryReasons.has(mail.reason)) return null;
  if (rules.some((rule) => rule.sender.toLowerCase() === mail.address.toLowerCase() && (!rule.accountId || rule.accountId === mail.accountId))) return null;
  const tab = protectCorrespondent(inboxTab(mail, rules), mail, known, rules);
  if (!settings.tabs.includes(tab as InboxAutopilotTab)) return null;
  const label = labels.get(tab) ?? tab;
  return { tab: tab as InboxAutopilotTab, reason: `Inbox autopilot: ${label} mail` };
}
