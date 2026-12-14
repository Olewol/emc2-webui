import { matchingRule, type RuleMail, type RuleMatch } from "./rules.js";
import type { Mail, Rule } from "./types.js";

// Inbox categories, in display order. Primary is the default for anything unsure.
export const inboxTabs = [
  { id: "primary", label: "Primary" },
  { id: "social", label: "Social" },
  { id: "promotions", label: "Promotions" },
  { id: "newsletters", label: "Newsletters" },
  { id: "transactions", label: "Transactions" },
  { id: "updates", label: "Updates" },
] as const;
export type InboxTab = (typeof inboxTabs)[number]["id"];
export type InboxDecision = { tab: InboxTab; source: "manual" | "teach" | "correspondent" | "protected" | "auto-label" | "gmail" | "sorting" | "pattern" | "default"; detail?: string; matchedUserTeachId?: string };

type InboxRule = RuleMatch & Pick<Rule, "category">;

type Classified = RuleMail & Pick<Mail, "sender" | "reason" | "labelIds" | "inboxTabOverride" | "autoLabels">;

// Codes, sign-in and security notices, support threads and replies always need the user.
// The password-notice alternatives are matched by a bounded scan below, so a
// long subject cannot rescan overlapping word runs on every candidate start.
const personal = /verification|verify|one[- ]time|\botp\b|passcode|security (alert|code|notice)|new sign[- ]?in|(sign[- ]?in|log[- ]?in) (attempt|alert|code|link|request)|two[- ]factor|\b2fa\b|support (ticket|request|case)|\bticket\s*#|\bcase\s*#|^(re|fwd?):/i;
// Heuristics only read this much of a subject or preview; display keeps all of it.
const classifyTextLimit = 4096;
const digit = (value: string, at: number) => value.charCodeAt(at) >= 48 && value.charCodeAt(at) <= 57;
/** Detect password notices by inspecting a bounded window around each occurrence. */
const passwordNotice = (value: string) => {
  const text = value.toLowerCase();
  for (let at = text.indexOf("password"); at >= 0; at = text.indexOf("password", at + 8)) {
    if (/\b(?:reset|change|forgot)\w{0,24}\s+(?:your\s+)?$/.test(text.slice(Math.max(0, at - 48), at))) return true;
    // No trailing boundary: "password changed" and "password changes" are the
    // same notice as "password change".
    if (/^\s+(?:reset|change)/.test(text.slice(at + 8, at + 24))) return true;
  }
  return false;
};
// A "code" word within 20 non-period characters of a 4+ digit run, either
// direction. The overlapping expressions rescanned every digit run once per
// start position; scanning each word boundary stays linear.
const codeNearDigits = (value: string) => {
  for (const match of value.matchAll(/\bcode\b/gi)) {
    const start = match.index, end = start + match[0].length;
    for (let i = start - 1; i >= 0 && i >= start - 20; i--) {
      if (value[i] === ".") break;
      if (!digit(value, i)) continue;
      let run = 1;
      while (i - run >= 0 && digit(value, i - run)) run++;
      if (run >= 4) return true;
      i -= run - 1;
    }
    for (let i = end; i < value.length && i <= end + 20; i++) {
      if (value[i] === ".") break;
      if (!digit(value, i)) continue;
      let run = 1;
      while (i + run < value.length && digit(value, i + run)) run++;
      if (run >= 4) return true;
      i += run - 1;
    }
  }
  return false;
};
const gmailCategories: Record<string, InboxTab> = {
  CATEGORY_PERSONAL: "primary",
  CATEGORY_SOCIAL: "social",
  CATEGORY_PROMOTIONS: "promotions",
  CATEGORY_FORUMS: "newsletters",
  CATEGORY_UPDATES: "updates",
};
// Reasons the AI sorter picks from (server/sorting.ts) that already name a category.
const reasonTabs: Record<string, InboxTab> = {
  Receipt: "transactions",
  Promotion: "promotions",
  Newsletter: "newsletters",
  Notification: "updates",
  "Security alert": "primary",
  "Needs a reply": "primary",
  "Action needed": "primary",
  Scheduling: "primary",
};
export const primaryReasons = new Set(Object.entries(reasonTabs).flatMap(([reason, tab]) => tab === "primary" ? [reason] : []));
const transactions = /receipt|invoice|your order|order (#|no\.|number|confirm|shipped|delivered)|shipp(ed|ing) (confirm|update)|payment|\bpaid\b|refund|billing|subscription|your plan|charged|transaction|statement is ready/i;
const socialSenders = /@([a-z0-9-]+\.)*(linkedin\.com|facebookmail\.com|facebook\.com|instagram\.com|x\.com|twitter\.com|reddit(mail)?\.com|discord\.com|skool\.com|tiktok\.com|pinterest\.com|quora\.com|threads\.net|bsky\.app)$/i;
const social = /commented on|mentioned you|new follower|followed you|connection request|reacted to|liked your|replied to your (post|comment)|invited you to (join|connect)/i;
const newsletterSenders = /@([a-z0-9-]+\.)*(substack\.com|beehiiv\.com|mailchimp(app)?\.com|convertkit\.com|ghost\.io|buttondown\.email|mail\.beehiiv\.com)$/i;
const newsletters = /newsletter|digest|weekly|roundup|this week in|issue #?\d+|edition|peek at the week/i;
const promotions = /\bsale\b|% off|discount|\bdeals?\b|\boffer\b|coupon|promo|limited time|free trial|save \$?\d|black friday|cyber monday|shop now|exclusive/i;
const automatedSenders = /^(no-?reply|do-?not-?reply|notifications?|alerts?|updates?|mailer|info|news)@|@(notifications?|alerts?|mail|email|e)\./i;
const updates = /notification|alert|reminder|update|status|activity|job alert|new jobs|has (moved|changed)/i;

/**
 * The inbox tab for a message. Order of trust: a Teach rule that marks the
 * sender important, personal mail (codes, security, support, replies), Gmail's
 * own category, the AI sorter's reason, then sender and subject patterns.
 */
const addressPattern = /[^\s<>,;"'()]+@[^\s<>,;"'()]+\.[^\s<>,;"'()]+/g;
type SentMail = Pick<Mail, "accountId" | "to"> & Partial<Pick<Mail, "cc" | "direction">>;
/** Addresses each account has written to, from cached Sent mail. */
export function correspondents(messages: Iterable<SentMail>): Map<string, Set<string>> {
  const known = new Map<string, Set<string>>();
  for (const mail of messages) {
    if (mail.direction !== "sent") continue;
    const addresses = known.get(mail.accountId) ?? new Set<string>();
    for (const value of `${mail.to || ""}, ${mail.cc || ""}`.slice(0, 20000).match(addressPattern) ?? []) addresses.add(value.toLowerCase());
    known.set(mail.accountId, addresses);
  }
  return known;
}
export function isCorrespondent(known: Map<string, Set<string>>, mail: Pick<Mail, "accountId" | "address">) {
  return !!known.get(mail.accountId)?.has(mail.address.toLowerCase());
}
/**
 * People you have written to stay in Primary whatever their category looks
 * like. Only your own Teach rule can move them; assistant rules cannot.
 */
export function protectCorrespondent(tab: InboxTab, mail: RuleMail & Pick<Mail, "accountId"> & Partial<Pick<Mail, "direction" | "inboxTabOverride">>,
  known: Map<string, Set<string>>, rules: InboxRule[] = [], matchedUserTeach?: boolean): InboxTab {
  if (tab === "primary" || mail.inboxTabOverride || mail.direction === "sent" || !isCorrespondent(known, { accountId: mail.accountId ?? "", address: mail.address })) return tab;
  if (matchedUserTeach !== undefined) return matchedUserTeach ? tab : "primary";
  const rule = matchingRule(mail, rules);
  return rule && !rule.agentId ? tab : "primary";
}

export function inboxDecision(mail: Classified, rules: InboxRule[] = []): InboxDecision {
  if (mail.inboxTabOverride) return { tab: mail.inboxTabOverride, source: "manual" };
  const rule = matchingRule(mail, rules);
  const decision = classifyInbox(mail, rule);
  return decision.tab !== "primary" && rule?.id && !rule.agentId ? { ...decision, matchedUserTeachId: rule.id } : decision;
}

function classifyInbox(mail: Classified, rule?: InboxRule): InboxDecision {
  const address = mail.address.toLowerCase();
  if (rule?.tab && inboxTabs.some(tab => tab.id === rule.tab)) return { tab: rule.tab, source: "teach", detail: rule.id };
  if (rule?.category === "important") return { tab: "primary", source: "teach", detail: rule.id };
  const subject = mail.subject.slice(0, classifyTextLimit);
  const text = `${subject} ${mail.preview}`.slice(0, classifyTextLimit);
  if (personal.test(subject) || personal.test(text) || passwordNotice(subject) || passwordNotice(text) || codeNearDigits(subject) || codeNearDigits(text)) return { tab: "primary", source: "protected" };
  if (!rule) {
    const routed = mail.autoLabels?.find(label => label.tab);
    if (routed?.tab) return { tab: routed.tab, source: "auto-label", detail: routed.id };
  }
  for (const id of mail.labelIds || []) if (Object.hasOwn(gmailCategories, id)) return { tab: gmailCategories[id], source: "gmail", detail: id };
  if (Object.hasOwn(reasonTabs, mail.reason)) return { tab: reasonTabs[mail.reason], source: "sorting", detail: mail.reason };
  if (transactions.test(text)) return { tab: "transactions", source: "pattern" };
  if (socialSenders.test(address) || social.test(text)) return { tab: "social", source: "pattern" };
  if (newsletterSenders.test(address) || newsletters.test(subject)) return { tab: "newsletters", source: "pattern" };
  if (promotions.test(text)) return { tab: "promotions", source: "pattern" };
  if (automatedSenders.test(address) || updates.test(subject)) return { tab: "updates", source: "pattern" };
  if (/newsletter or promotion/i.test(mail.reason)) return { tab: "newsletters", source: "sorting", detail: "Newsletter or promotion" };
  return { tab: "primary", source: "default" };
}

export function inboxTab(mail: Classified, rules: InboxRule[] = []): InboxTab {
  return inboxDecision(mail, rules).tab;
}
