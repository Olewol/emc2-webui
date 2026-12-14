import assert from "node:assert/strict";
import { test } from "node:test";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { JSDOM } from "jsdom";
import type { Account, ProviderSearchResult } from "../shared/types";
import type { Api } from "./api";
import { providerSearchCoverage } from "./provider-search";
import { ProviderSearch } from "./mail/ProviderSearch";

const result = (over: Partial<ProviderSearchResult>): ProviderSearchResult =>
  ({ accountId: "a", source: "gmail", limit: 100, examined: 0, imported: 0, complete: true, narrowed: [], ...over });

test("provider search coverage names the source, scope and remaining matches", () => {
  assert.equal(providerSearchCoverage(result({})), "Searched older mail in Gmail: no matches.");
  assert.equal(providerSearchCoverage(result({ source: "microsoft" })), "Searched older mail in Outlook: no matches.");
  assert.equal(providerSearchCoverage(result({ examined: 1, imported: 1 })), "Searched older mail in Gmail: 1 match, 1 new.");
  assert.equal(providerSearchCoverage(result({ examined: 5, imported: 5 })), "Searched older mail in Gmail: 5 matches, 5 new.");
  assert.equal(providerSearchCoverage(result({ examined: 100, imported: 12, complete: false })), "Searched older mail in Gmail: the first 100 matches, 12 new. More remain on the server.");
  assert.equal(providerSearchCoverage(result({ source: "imap", examined: 3, imported: 3, mailboxes: ["archive", "sent"] })), "Searched older mail in Archive and Sent: 3 matches, 3 new.");
  assert.equal(providerSearchCoverage(result({ source: "imap", examined: 3, imported: 3, mailboxes: ["all"] })), "Searched older mail in All Mail: 3 matches, 3 new.");
  assert.equal(providerSearchCoverage(result({ examined: 5, imported: 5, narrowed: ["account:", "is:pinned"] })), "Searched older mail in Gmail: 5 matches, 5 new. Account and pinned filters were checked on this device.");
  const dates = { oldest: Date.UTC(2019, 4, 2, 23), newest: Date.UTC(2024, 0, 9) };
  assert.equal(providerSearchCoverage(result({ examined: 5, imported: 2, dates })), "Searched older mail in Gmail: 5 matches, 2 new, dated 2019-05-02 to 2024-01-09.");
  assert.equal(providerSearchCoverage(result({ examined: 1, imported: 0, dates: { oldest: dates.newest, newest: dates.newest + 1000 } })), "Searched older mail in Gmail: 1 match, none new, dated 2024-01-09.");
  assert.equal(providerSearchCoverage(result({ source: "imap", mailboxes: ["archive", "sent"], examined: 100, imported: 4, complete: false, dates, narrowed: ["has:attachment", "filename:"] })),
    "Searched older mail in Archive and Sent: the first 100 matches, 4 new, dated 2019-05-02 to 2024-01-09. More remain on the server. Attachment and file name filters were checked on this device.");
});

async function fixture() {
  const dom = new JSDOM('<div id="root"></div>', { url: "http://localhost" });
  const globals = { window: dom.window, document: dom.window.document, HTMLElement: dom.window.HTMLElement, IS_REACT_ACT_ENVIRONMENT: true };
  const previous = new Map(Object.keys(globals).map(key => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  for (const [key, value] of Object.entries(globals)) Object.defineProperty(globalThis, key, { configurable: true, value });
  const container = document.getElementById("root")!;
  const root = createRoot(container);
  let closed = false;
  return { container, root, async close() { if (closed) return; closed = true; await act(async () => root.unmount()); dom.window.close(); for (const [key, value] of previous) if (value) Object.defineProperty(globalThis, key, value); else Reflect.deleteProperty(globalThis, key); } };
}

const account: Account = { id: "a", email: "one@example.test", provider: "imap", name: "Personal" };

test("a pinned-only query explains why there is no older-mail action", async () => {
  const ui = await fixture();
  const requests: unknown[] = [];
  const api: Api = async (_url, _method, body) => { requests.push(body); return result({}) as never; };
  const render = (query: string) => act(async () => ui.root.render(
    <ProviderSearch api={api} query={query} account={account} accountName="Personal" blocked={false} visible reload={async () => {}} />));
  try {
    await render("is:pinned");
    assert.match(ui.container.textContent!, /To search older mail, add a search term the provider can match\./);
    assert.equal(ui.container.querySelector("button"), null);
    assert.deepEqual(requests, []);
    await render("is:pinned receipt");
    await act(async () => ui.container.querySelector("button")!.click());
    assert.deepEqual(requests, [{ query: "is:pinned receipt" }]);
  } finally { await ui.close(); }
});

test("older mail search asks the provider only on activation and reports coverage", async () => {
  const ui = await fixture();
  const requests: { url: string; method?: string; body: unknown; signal?: AbortSignal; resolve: (value: ProviderSearchResult) => void }[] = [];
  const api: Api = (url, method, body, signal) => new Promise(resolve => requests.push({ url, method, body, signal, resolve: value => resolve(value as never) }));
  let reloads = 0;
  const render = (selected: Account | undefined, query: string) => act(async () => ui.root.render(
    <ProviderSearch api={api} query={query} account={selected} accountName={selected ? "Personal" : ""} blocked={false} visible reload={() => { reloads++; return Promise.resolve(); }} />));
  try {
    await render(account, "needle");
    assert.equal(requests.length, 0, "nothing is requested before the button is clicked");
    const button = ui.container.querySelector("button")!;
    assert.match(button.textContent!, /Search older mail in Personal/);
    await act(async () => button.click());
    assert.equal(requests.length, 1, "one click sends one request");
    assert.equal(requests[0].url, "/accounts/a/search");
    assert.equal(requests[0].method, "POST");
    assert.deepEqual(requests[0].body, { query: "needle" });
    assert.match(ui.container.querySelector('[role="status"]')!.textContent!, /Searching Personal/);
    await act(async () => requests[0].resolve(result({ source: "imap", examined: 4, imported: 4, mailboxes: ["archive", "sent"] })));
    assert.equal(ui.container.querySelector('[role="status"]')!.textContent, "Personal: Searched older mail in Archive and Sent: 4 matches, 4 new. Limit: 100 provider matches.");
    assert.equal(reloads, 1, "imported mail reloads when no desktop mail-changed bridge exists");

    await act(async () => ui.root.render(
      <ProviderSearch api={api} query="again" account={account} accountName="Personal" blocked={false} visible reload={() => Promise.resolve()} />));
    await act(async () => ui.container.querySelector("button")!.click());
    assert.equal(requests.length, 2);
    const cancel = [...ui.container.querySelectorAll("button")].find((item) => item.textContent === "Cancel")!;
    await act(async () => cancel.click());
    assert.equal(requests[1].signal?.aborted, true, "Cancel aborts the request");
    await act(async () => requests[1].resolve(result({ examined: 4, imported: 4 })));
    assert.equal(ui.container.querySelector('[role="status"]'), null, "a cancelled run never shows coverage");
    assert.match(ui.container.querySelector("button")!.textContent!, /Search older mail in Personal/);

    await render(undefined, "again");
    assert.match(ui.container.textContent!, /Choose an account to search older mail\./);
    assert.equal(ui.container.querySelector("button"), null, "all accounts offers no request");
    assert.equal(requests.length, 2);
  } finally { await ui.close(); }
});

test("an attachment-only query explains the IMAP limit instead of offering a search", async () => {
  const ui = await fixture();
  let requests = 0;
  const api: Api = () => { requests++; return new Promise(() => {}); };
  const render = (selected: Account, query: string) => act(async () => ui.root.render(
    <ProviderSearch api={api} query={query} account={selected} accountName="Personal" blocked={false} visible reload={() => Promise.resolve()} />));
  try {
    await render(account, "has:attachment -filename:draft");
    assert.equal(ui.container.querySelector("button"), null);
    assert.equal(ui.container.querySelector('[role="alert"]'), null, "the limit is not an error");
    assert.match(ui.container.textContent!, /IMAP can’t search attachments alone\. Add a word, sender, subject or date to search older mail\./);
    await render(account, "invoice has:attachment");
    assert.match(ui.container.querySelector("button")!.textContent!, /Search older mail in Personal/, "a searchable term brings the button back");
    await render({ ...account, provider: "gmail" }, "has:attachment");
    assert.match(ui.container.querySelector("button")!.textContent!, /Search older mail in Personal/, "Gmail searches attachments itself");
    await render({ ...account, provider: "microsoft" }, "filename:plan");
    assert.match(ui.container.querySelector("button")!.textContent!, /Search older mail in Personal/, "Microsoft searches older mail for attachment-only queries");
    await render({ ...account, provider: "microsoft" }, "has:attachment");
    assert.match(ui.container.querySelector("button")!.textContent!, /Search older mail in Personal/, "Outlook can fetch matches for local attachment filtering");
    assert.match(ui.container.textContent!, /Outlook search.*100 provider matches/);
    assert.equal(requests, 0);
  } finally { await ui.close(); }
});

test("the provider picker uses supplied private labels and never searches on selection", async () => {
  const ui = await fixture();
  const requests: string[] = [];
  const api: Api = async (url) => { requests.push(url); return result({ accountId: "b" }) as never; };
  try {
    await act(async () => ui.root.render(<ProviderSearch api={api} query="needle" choices={[
      { account, label: "IMAP 1" },
      { account: { ...account, id: "b", provider: "gmail-imap" }, label: "Gmail 2" },
    ]} accountName="" blocked={false} visible reload={async () => {}} />));
    const picker = ui.container.querySelector("select")!;
    picker.focus();
    assert.equal(ui.container.ownerDocument.activeElement, picker);
    assert.doesNotMatch(ui.container.innerHTML, /example\.test/);
    await act(async () => {
      picker.value = "b";
      picker.dispatchEvent(new ui.container.ownerDocument.defaultView!.Event("change", { bubbles: true }));
    });
    assert.deepEqual(requests, []);
    assert.match(ui.container.textContent!, /All Mail, when available.*100 provider matches/);
    await act(async () => ui.container.querySelector("button")!.click());
    assert.deepEqual(requests, ["/accounts/b/search"]);
  } finally { await ui.close(); }
});

test("a query or account change cancels a running search", async () => {
  const ui = await fixture();
  const requests: { signal?: AbortSignal; resolve: (value: ProviderSearchResult) => void }[] = [];
  const api: Api = (_url, _method, _body, signal) => new Promise(resolve => requests.push({ signal, resolve: value => resolve(value as never) }));
  try {
    await act(async () => ui.root.render(
      <ProviderSearch api={api} query="needle" account={account} accountName="Personal" blocked={false} visible reload={() => Promise.resolve()} />));
    await act(async () => ui.container.querySelector("button")!.click());
    assert.equal(requests.length, 1);
    await act(async () => ui.root.render(
      <ProviderSearch api={api} query="changed" account={account} accountName="Personal" blocked={false} visible reload={() => Promise.resolve()} />));
    assert.equal(requests[0].signal?.aborted, true, "a changed query aborts the run");
    await act(async () => requests[0].resolve(result({ examined: 4, imported: 4 })));
    assert.equal(ui.container.querySelector('[role="status"]'), null, "stale results never render");
  } finally { await ui.close(); }
});
