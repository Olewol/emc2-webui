import { Notice } from "../ui/Toasts";
import { Redact } from "../ui/Privacy";
import { useEffect, useRef, useState } from "react";
import { providerSearchPlan } from "../../shared/mail-search";
import type { Account, ProviderSearchResult } from "../../shared/types";
import type { Api } from "../api";
import { imapAttachmentOnly, providerSearchCoverage, providerSearchScope } from "../provider-search";

type Run = { key: string } & (
  | { phase: "running" }
  | { phase: "done"; result: ProviderSearchResult }
  | { phase: "failed"; message: string });

// One explicit older-mail search for the selected account. It never runs on
// its own: the button starts it, Cancel aborts it, and a query or account
// change cancels and forgets any run.
export function ProviderSearch({ api, query, account: scopedAccount, accountName: scopedName, choices = [], blocked, visible, reload }: {
  api: Api;
  query: string;
  account?: Account;
  accountName: string;
  choices?: { account: Account; label: string }[];
  blocked: boolean;
  visible: boolean;
  reload: () => Promise<unknown>;
}) {
  const [picked, setPicked] = useState("");
  const choice = choices.find(item => item.account.id === picked) ?? (choices.length === 1 ? choices[0] : undefined);
  const account = scopedAccount ?? choice?.account;
  const accountName = scopedAccount ? scopedName : choice?.label ?? "";
  const key = JSON.stringify([scopedAccount?.id, account?.id, query]);
  const [run, setRun] = useState<Run>();
  const request = useRef<AbortController | undefined>(undefined);
  useEffect(() => {
    setRun(undefined);
    return () => { request.current?.abort(); request.current = undefined; };
  }, [key]);
  if (!visible || !query.trim()) return null;
  const plan = providerSearchPlan(query);
  if ("error" in plan) return <div className="provider-search"><span>To search older mail, {plan.error.charAt(0).toLowerCase() + plan.error.slice(1)}</span></div>;
  const attachmentsNeedTerm = (account?.provider === "imap" || account?.provider === "gmail-imap") && imapAttachmentOnly(query);
  const state = run?.key === key ? run : undefined;
  const start = () => {
    if (!account || attachmentsNeedTerm || request.current) return;
    const controller = new AbortController();
    request.current = controller;
    setRun({ key, phase: "running" });
    void api<ProviderSearchResult>(`/accounts/${encodeURIComponent(account.id)}/search`, "POST", { query }, controller.signal).then((result) => {
      if (controller.signal.aborted) return;
      setRun({ key, phase: "done", result });
      // Imported mail otherwise arrives through the desktop mail-changed event.
      if (result.imported > 0 && !window.desktop?.onMailChanged) void reload().catch(() => {});
    }, (error: unknown) => {
      if (controller.signal.aborted) return;
      setRun({ key, phase: "failed", message: error instanceof Error && error.message ? error.message : "Older mail search failed. Cached results are unchanged." });
    }).finally(() => { if (request.current === controller) request.current = undefined; });
  };
  return <div className="provider-search">
    {!scopedAccount && choices.length > 1 && <label>Provider account{" "}
      <select value={choice?.account.id ?? ""} onChange={event => setPicked(event.currentTarget.value)}>
        <option value="">Choose an account</option>
        {choices.map(({ account, label }) => <option key={account.id} value={account.id}>{label}</option>)}
      </select>
    </label>}
    {state?.phase === "running" ? <>
      <span role="status">Searching {accountName}…</span>
      <button type="button" className="button" onClick={() => { request.current?.abort(); request.current = undefined; setRun(undefined); }}>Cancel</button>
    </> : account && (attachmentsNeedTerm
      ? <p className="search-note" role="status">IMAP can’t search attachments alone. Add a word, sender, subject or date to search older mail.</p>
      : <button type="button" className="button" disabled={blocked} onClick={start}>Search older mail in {accountName}</button>)}
    {!account && <span>Choose an account to search older mail.</span>}
    {account && !attachmentsNeedTerm && state?.phase !== "done" && <span>{providerSearchScope(account.provider)}</span>}
    {state?.phase === "done" && <span role="status"><Redact text={`${accountName}: ${providerSearchCoverage(state.result)} Limit: ${state.result.limit} provider matches.`} /></span>}
    {state?.phase === "failed" && <Notice text={state.message} />}
  </div>;
}
