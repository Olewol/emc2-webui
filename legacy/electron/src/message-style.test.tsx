import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { renderToStaticMarkup } from "react-dom/server";
import { MessageText } from "./mail/MessageContent";
import { FormattedMail } from "./mail/FormattedMail";
import { AppearanceSettings } from "./settings/AppearanceSettings";
import { defaultAppearance } from "./appearance";
import type { Mail } from "../shared/types";
import { MailList } from "./mail/MailList";
import { BulkSelectionContext, selectionKey } from "./mail/bulk-selection";
import { InboxTabs } from "./mail/InboxTabs";
import { inboxTabs } from "../shared/inbox-tabs";

// The stylesheet entry imports one file per area; jsdom does not follow @import.
const stylesheet = () => readFileSync(new URL("./style.css", import.meta.url), "utf8")
  .match(/@import "[^"]+";/g)!
  .map((line) => readFileSync(new URL(line.slice(9, -2), import.meta.url), "utf8")).join("\n");

test("rendered mail rows keep their gutter across checkbox states after the complete stylesheet cascade", () => {
  const mail: Mail = { id: "a:1", accountId: "a", remoteId: "1", sender: "Team", address: "sender@example.com",
    to: "reader@example.com", subject: "Work", preview: "Preview", body: "", date: 1, unread: true,
    category: "important", relevance: 2, reason: "", archived: false, snoozedUntil: null };
  const dom = new JSDOM("<!doctype html>");
  try {
    dom.window.document.head.insertAdjacentHTML("beforeend", `<style>${stylesheet()}</style>`);
    for (const density of ["compact", "comfortable"] as const) for (const narrow of [false, true]) {
      for (const state of ["absent", "unchecked", "checked"] as const) {
        const selected = new Set(state === "checked" ? [selectionKey(mail)] : []);
        dom.window.document.body.innerHTML = renderToStaticMarkup(<div className={`list ${density}`}>
          <BulkSelectionContext.Provider value={state === "absent" ? null : { selected, disabled: false, toggle: () => {} }}>
            <MailList messages={[mail]} selectedId={undefined} density={density} narrow={narrow} sort="newest"
              opening="double" accounts={[]} listRef={{ current: null }} focusSelection={false}
              onOpen={() => {}} onSelect={() => {}} onMenu={() => {}} onMenuKey={() => {}} />
          </BulkSelectionContext.Provider>
        </div>);
        const context = `${density}, narrow=${narrow}, checkbox=${state}`;
        const row = dom.window.document.querySelector(".mail-window-row > .mail-row > .row")!;
        const checkbox = dom.window.document.querySelector(".mail-select");
        assert.ok(row, context);
        assert.equal(checkbox?.getAttribute("aria-checked"), state === "absent" ? undefined : String(state === "checked"), context);
        // Rows without selection use the plain inset. When selection is
        // available, content moves behind a persistent left rail whose
        // checkbox aligns with Select all.
        assert.equal(dom.window.getComputedStyle(row).paddingLeft, state === "absent" ? "var(--row-gutter, 16px)" : "calc(var(--row-gutter, 16px) + var(--row-select-room))", context);
        assert.equal(dom.window.getComputedStyle(dom.window.document.querySelector(".list")!)
          .getPropertyValue("--row-gutter"), "var(--row-inset)", context);
        if (checkbox) {
          const style = dom.window.getComputedStyle(checkbox);
          assert.equal(style.position, "absolute", context);
          assert.equal(style.left, "calc(var(--row-inset, var(--select-gutter)) + 7px * var(--text-scale, 1))", context);
          assert.equal(style.right, "auto", context);
          assert.equal(style.top, "50%", context);
          assert.equal(style.transform, "translateY(-50%)", context);
        }
      }
    }
    // Touch keeps a visible checkbox column ahead of the avatar.
    assert.match(stylesheet(), /@media not \(\(hover: hover\) and \(pointer: fine\)\) \{\s*\.list \{ --row-gutter: calc\(var\(--row-inset\) \+ 16px/);
    assert.match(stylesheet(), /@media \(width >= 760px\) and \(hover: hover\) and \(pointer: fine\) \{\s*\.list \.mail-select \{ opacity: 0;/,
      "pointer rows hide resting checkboxes");
    assert.match(stylesheet(), /\.list:has\(\.mail-select\[aria-checked="true"\]\) \.mail-select \{ opacity: 1;/,
      "active bulk selection reveals every row checkbox");
    assert.match(stylesheet(), /\.list \.row::before\s*\{[^}]*inset:\s*1px 8px[^}]*border-radius:\s*8px/s,
      "row state paints as an inset rounded pill");
    assert.match(stylesheet(), /\.list \.row-actions\s*\{[^}]*z-index:\s*2/s,
      "hover actions stay above row content inside the inset pill");
    assert.match(stylesheet(), /@media \(forced-colors: active\) \{\s*\.list \.row:focus-visible \{ outline:\s*2px solid Highlight/s,
      "forced colors keeps a real keyboard focus outline");
  } finally { dom.window.close(); }
});

test("unread dots badge the avatar corner in every layout and the account dot stays inline on the meta line", () => {
  const accounts = [
    { id: "a", email: "one@example.test", provider: "imap" as const },
    { id: "b", email: "two@example.test", provider: "gmail" as const },
  ];
  const mail: Mail = { id: "a:1", accountId: "a", remoteId: "1", sender: "Team", address: "sender@example.com",
    to: "reader@example.com", subject: "Work", preview: "Preview", body: "", date: 1, unread: true,
    category: "important", relevance: 2, reason: "", archived: false, snoozedUntil: null };
  const dom = new JSDOM("<!doctype html>");
  try {
    dom.window.document.head.insertAdjacentHTML("beforeend", `<style>${stylesheet()}</style>`);
    const rules = stylesheet();
    // The badge hangs off the avatar's lower-right corner, ringed by the row
    // surface through --unread-ring in every hover, bulk and selected state.
    assert.match(rules, /\.avatar \.unread-dot \{[^}]*right:\s*-2px[^}]*bottom:\s*-2px[^}]*box-shadow:\s*0 0 0 2px var\(--unread-ring/s);
    assert.match(rules, /\.mail-row:hover \.row:not\(\.selected\) \{ --unread-ring: var\(--row-hover-bed\)/);
    assert.match(rules, /\.list \.row\.selected \{ --unread-ring: var\(--hover\)/);
    assert.match(rules, /\.list \.mail-row\.bulk-selected > \.row \{ --unread-ring: var\(--accent-soft\)/);
    assert.match(rules, /\.workspace\[data-reader-open\] \.list \.row\.selected \{ --unread-ring: var\(--selected-card\)/);
    // Headers keep sharing the one selection gutter with the row checkboxes.
    assert.match(rules, /\.mail-view-head[^}]*padding-inline-start:\s*var\(--select-gutter\)/);
    assert.match(rules, /\.mail-category-bar[^}]*var\(--select-gutter\)/);
    // A narrow list column reuses the compact avatar so sender text keeps room.
    assert.match(rules, /@container \(max-width: 400px\) \{\s*\.list \.mail-row:has\(> \.row\.card\) \{[^}]*--avatar-size:\s*24px/s);
    for (const [density, narrow, isCard] of [["compact", false, false], ["compact", true, true], ["comfortable", false, false]] as const) {
      const context = `${density}, narrow=${narrow}`;
      dom.window.document.body.innerHTML = renderToStaticMarkup(<div className={`list ${density}`}>
        <MailList messages={[mail]} selectedId={undefined} density={density} narrow={narrow} sort="newest"
          opening="double" accounts={accounts} listRef={{ current: null }} focusSelection={false}
          onOpen={() => {}} onSelect={() => {}} onMenu={() => {}} onMenuKey={() => {}} />
      </div>);
      const row = dom.window.document.querySelector(".mail-window-row > .mail-row > .row")!;
      assert.ok(row, context);
      const dots = [...row.querySelectorAll(".unread-dot")];
      assert.equal(dots.length, 1, context);
      assert.ok(dots[0].parentElement?.classList.contains("avatar"), `${context}: every layout badges the avatar`);
      // No earlier layer may hide the avatar that carries the unread badge.
      assert.notEqual(dom.window.getComputedStyle(row.querySelector(".avatar")!).display, "none", `${context}: avatar visible`);
      assert.doesNotMatch(rules, /\.avatar > :not\(\.unread-dot\)\s*\{[^}]*opacity:\s*0(?:[;}])/, `${context}: hover and selection never hide the sender avatar`);
      assert.doesNotMatch(rules, /\.row\.card::after\s*\{\s*left:\s*18px/, `${context}: no layer pins the hairline into the avatar slot`);
      // Every message is the only child of its window wrapper, so a
      // :last-child rule would hide every hairline.
      assert.equal(row.closest(".mail-window-row")?.children.length, 1, context);
      assert.doesNotMatch(rules, /\.mail-row:last-child \.row::after/, `${context}: hairlines are not hidden on every row`);
      assert.equal(dots[0].getAttribute("aria-hidden"), "true", context);
      const accountDot = row.querySelector(".row-account .account-dot");
      assert.ok(accountDot, context);
      assert.equal(accountDot!.nextElementSibling?.textContent, "one@example.test", context);
      if (isCard) assert.equal(dom.window.getComputedStyle(accountDot!).verticalAlign, "middle", context);
    }
  } finally { dom.window.close(); }
});

test("Inbox categories keep every readable name on one row while the bar has room", () => {
  const dom = new JSDOM("<!doctype html>");
  try {
    dom.window.document.head.insertAdjacentHTML("beforeend", `<style>${stylesheet()}</style>`);
    for (const reading of ["full", "split"]) for (const active of inboxTabs) {
      dom.window.document.body.innerHTML = renderToStaticMarkup(<div className="app"><div className="app-main"><div className="mail-view">
        <div className="mail-category-bar"><div className="rail-select" /><InboxTabs tab={active.id} unread={new Map(inboxTabs.map(({ id }) => [id, 3]))} onTab={() => {}} /></div>
        <div className={`workspace${reading === "split" ? " split" : ""}`} />
      </div></div></div>);
      if (reading === "split") {
        const strip = dom.window.getComputedStyle(dom.window.document.querySelector(".inbox-tabs")!);
        assert.equal(strip.display, "flex", "the strip stays a flex row, never a grid");
        assert.equal(strip.flexWrap, "nowrap", "categories keep one row beside the reader");
        const bar = dom.window.getComputedStyle(dom.window.document.querySelector(".mail-category-bar")!);
        assert.equal(bar.height, "44px", "the base rail keeps its single-row height before the desktop Zen compaction");
        assert.equal(bar.alignItems, "center", "the select-all stays centred on the row");
        assert.ok(["", "0", "0px"].includes(dom.window.getComputedStyle(dom.window.document.querySelector(".rail-select")!).marginTop), "the two-row midline offset is gone");
      }
      for (const button of dom.window.document.querySelectorAll<HTMLButtonElement>(".inbox-tabs button")) {
        const label = button.querySelector(".tab-label")!;
        const style = dom.window.getComputedStyle(label);
        const selected = button.getAttribute("aria-current") === "page";
        assert.equal(button.title, label.textContent);
        assert.equal(style.position, "static", `${reading}: ${button.title} keeps its name on the row`);
        assert.ok(button.querySelector("svg"));
        assert.notEqual(dom.window.getComputedStyle(button.querySelector(".tab-count")!).display, "none");
      }
    }
  } finally { dom.window.close(); }
});

test("theme choices grow above accent swatches without inheriting the mail-row height", () => {
  const dom = new JSDOM("<!doctype html>");
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", { configurable: true, value: dom.window });
  try {
    const document = dom.window.document;
    document.body.innerHTML = renderToStaticMarkup(<>
      <AppearanceSettings value={defaultAppearance} scheme="dark" onChange={() => true} />
      <div className="row" />
    </>);
    document.head.insertAdjacentHTML("beforeend", `<style>${stylesheet()}</style>`);
    const height = (selector: string) => dom.window.getComputedStyle(document.querySelector(selector)!).height;
    assert.ok(["", "auto"].includes(height(".settings-row.stacked")), "Theme rows must grow with their previews and labels");
    assert.equal(height(".theme-preview"), "56px");
    assert.equal(height(".accent-choices button"), "22px");
    assert.equal(height(".row"), "calc(var(--mail-row-medium) * var(--text-scale, 1))", "Mail rows keep shared scaled windowing geometry");
  } finally {
    if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
    else Reflect.deleteProperty(globalThis, "window");
    dom.window.close();
  }
});

test("image status styles preserve body paragraph size, spacing and sender presentation", () => {
  const markup = renderToStaticMarkup(<section className="message-images">
    <div className="message-body"><MessageText text="Plain text" />
      <FormattedMail html='<p>Formatted text</p><p style="font-size:24px">Large text</p>'
        showImages={false} privacy={false} renderText={(text) => text} redactText={(text) => text} />
    </div><p role="status">Loading images</p>
  </section>);
  const dom = new JSDOM(`<style></style>${markup}`);
  try {
    const document = dom.window.document;
    document.querySelector("style")!.textContent = stylesheet();
    // jsdom does not resolve inherited font sizes, so read the first specified ancestor.
    const fontSize = (element: Element): string => {
      for (let current: Element | null = element; current; current = current.parentElement) {
        const size = dom.window.getComputedStyle(current).fontSize;
        if (size) return size;
      }
      return "";
    };
    const paragraphs = [...document.querySelectorAll(".message-body p")];
    assert.deepEqual(paragraphs.map(fontSize), [15, 15, 24].map(size => `calc(${size}px * var(--text-scale, 1))`));
    assert.deepEqual(paragraphs.map((p) => dom.window.getComputedStyle(p).marginBottom), ["18px", "18px", "18px"]);
    assert.equal(fontSize(document.querySelector('[role="status"]')!), "calc(13px * var(--text-scale, 1))");
  } finally { dom.window.close(); }
});

test("sender colors, backgrounds, borders and links use the app theme", () => {
  const markup = renderToStaticMarkup(<div className="message-body">
    <FormattedMail html='<table bgcolor="#fff" style="border:2px solid #000"><tbody><tr><td style="color:black;background:#fff;border:1px dashed red">Text <a href="https://example.com" style="color:black"><strong style="color:black">Link</strong></a><a href="javascript:alert(1)">Unsafe</a></td></tr></tbody></table>'
      showImages={false} privacy={false} renderText={(text) => text} redactText={(text) => text} />
  </div>);
  const dom = new JSDOM(markup);
  try {
    const document = dom.window.document;
    const css = stylesheet();
    document.head.insertAdjacentHTML("beforeend", `<style>${css}</style>`);
    const table = document.querySelector("table")!;
    const cell = document.querySelector("td")!;
    const link = document.querySelector("a")!;
    assert.match(table.getAttribute("style") || "", /border:\s*2px solid var\(--line\)/);
    // jsdom drops declarations after a border shorthand containing a CSS variable.
    assert.match(table.getAttribute("style") || "", /background-color:\s*transparent/);
    assert.equal(cell.style.color, "");
    assert.match(cell.getAttribute("style") || "", /background-color:\s*transparent/);
    assert.match(cell.getAttribute("style") || "", /border:\s*1px dashed var\(--line\)/);
    assert.equal(link.style.color, "var(--link)");
    assert.equal((link.querySelector("strong") as HTMLElement).style.color, "");
    assert.equal((cell.querySelector("span") as HTMLElement).style.color, "");
    assert.equal((cell.querySelector("span") as HTMLElement).style.textDecoration, "");
    assert.match(css, /\.formatted-mail a\s*\{[^}]*text-decoration-thickness:\s*1px/);
  } finally { dom.window.close(); }
});
