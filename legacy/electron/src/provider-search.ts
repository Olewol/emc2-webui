import { providerSearchPlan } from "../shared/mail-search";
import { providerSearchLimit, type Account, type ProviderSearchResult } from "../shared/types";

export function providerSearchScope(provider: Account["provider"]): string {
  const scope = provider === "gmail" ? "Gmail search" : provider === "microsoft" ? "Outlook search"
    : provider === "gmail-imap" ? "All Mail, when available" : "Archive and Sent, when declared";
  return `${scope}. Up to ${providerSearchLimit} provider matches per search.`;
}

// IMAP SEARCH has no attachment key, so these queries leave nothing to send.
export function imapAttachmentOnly(query: string): boolean {
  const plan = providerSearchPlan(query);
  return !("error" in plan) && plan.terms.length > 0 && plan.terms.every((term) => term.kind === "attachment" || term.kind === "filename");
}

// One line naming what the provider actually searched and what it found.
// Cached results stay labelled "Cached"; this describes only the provider run.
export function providerSearchCoverage(result: ProviderSearchResult): string {
  const mailboxes = { archive: "Archive", all: "All Mail", sent: "Sent" } as const;
  const label = result.source === "gmail" ? "Searched older mail in Gmail"
    : result.source === "microsoft" ? "Searched older mail in Outlook"
    : result.mailboxes?.length ? `Searched older mail in ${result.mailboxes.map((mailbox) => mailboxes[mailbox]).join(" and ")}`
    : "Searched older mail over IMAP";
  const local = { "account:": "Account", "is:pinned": "Pinned", "body:": "Excluded body", "has:attachment": "Attachment", "filename:": "File name" } as const;
  // UTC days, the same calendar the before: and after: operators use.
  const day = (at: number) => new Date(at).toISOString().slice(0, 10);
  const dates = !result.dates ? "" : day(result.dates.oldest) === day(result.dates.newest) ? `, dated ${day(result.dates.oldest)}`
    : `, dated ${day(result.dates.oldest)} to ${day(result.dates.newest)}`;
  const found = `${result.examined} ${result.examined === 1 ? "match" : "matches"}, ${result.imported || "none"} new${dates}`;
  const coverage = result.examined === 0 && result.complete ? `${label}: no matches.`
    : result.complete ? `${label}: ${found}.`
    : `${label}: the first ${found}. More remain on the server.`;
  if (!result.narrowed.length) return coverage;
  const names = result.narrowed.map((term, index) => index ? local[term].toLowerCase() : local[term]);
  const filters = names.length === 1 ? names[0] : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
  return `${coverage} ${filters} ${names.length === 1 ? "filter was" : "filters were"} checked on this device.`;
}
