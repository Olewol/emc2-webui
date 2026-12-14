import { test } from "node:test";
import assert from "node:assert/strict";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { renderToStaticMarkup } from "react-dom/server";
import { JSDOM } from "jsdom";
import { MessageImages, MessageText, ReaderContent, type ContentResult } from "./mail/MessageContent";
import { PrivacyContext } from "./ui/Privacy";
import { RemoteImagesContext } from "./ui/RemoteImages";
import { imageSource, type MailImage } from "../shared/types";

const image: MailImage = { src: "https://images.example.com/photo.png", alt: "Photo for alice@example.com" };

test("discarded tiny copies cannot block an ordinary image in the reader", () => {
  const html = `<form><div><img src="${image.src}" width="1" height="1"></div></form>
    <p>Newsletter</p><img src="${image.src}" width="240" height="120" alt="Photo">`;
  const markup = renderToStaticMarkup(<ReaderContent mail={{ id: "duplicate", html, attachments: [] }}
    loadImages={async () => ({ images: [] })} />);
  const { document } = new JSDOM(markup).window;
  assert.deepEqual([...document.querySelectorAll("img")].map((img) => img.alt), ["Photo"]);
  assert.doesNotMatch(document.body.textContent!, /likely tracking images blocked/i);
});

test("the tracking notice uses the shared button and blocked images leave no empty boxes", () => {
  const html = '<p>Newsletter signature</p><img src="https://images.example.com/open-pixel.png" alt="Tracker">';
  const markup = renderToStaticMarkup(<ReaderContent mail={{ id: "tracker", html, attachments: [] }}
    loadImages={async () => ({ images: [] })} />);
  const { document } = new JSDOM(markup).window;
  assert.equal(document.querySelector("button.button")?.textContent, "Show blocked images");
  assert.equal(document.querySelector(".formatted-mail img, .formatted-mail-image-placeholder"), null);
});

test("tracker-only HTML leaves the plain-text body readable", () => {
  const html = '<table><tr><td><img src="https://images.example.com/receipt.png" width="1" height="1"></td></tr></table>';
  const markup = renderToStaticMarkup(<ReaderContent mail={{ id: "pixel-only", html, body: "Plain-text newsletter", images: [], attachments: [] }}
    loadImages={async () => ({ images: [] })} />);
  const { document } = new JSDOM(markup).window;
  assert.equal(document.querySelector(".formatted-mail-fallback")?.textContent, "Plain-text newsletter");
  assert.equal(document.querySelector("img"), null);
  assert.equal(document.querySelector("button.button")?.textContent, "Show blocked images");
});

test("only a deliberate, message-local reveal exposes likely trackers to the image loader", async (t) => {
  const dom = new JSDOM("<!doctype html><div id='root'></div>");
  const globals = { window: dom.window, document: dom.window.document, IS_REACT_ACT_ENVIRONMENT: true };
  for (const [name, value] of Object.entries(globals)) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, name);
    Object.defineProperty(globalThis, name, { configurable: true, value });
    t.after(() => previous ? Object.defineProperty(globalThis, name, previous) : Reflect.deleteProperty(globalThis, name));
  }
  const container = dom.window.document.getElementById("root")!;
  const root = createRoot(container);
  const logo = "https://images.example.com/logo.png";
  const icon = "https://images.example.com/tiny-icon.png";
  const divider = "https://images.example.com/rule.png";
  const tiny = "https://images.example.com/message/131";
  const known = "https://track.customer.io/open/131";
  const transparent = "https://images.example.com/message/132";
  const html = `<p>Newsletter</p><table width="600"><tbody><tr><td><img src="${logo}" width="400" style="max-width:100%"><img src="${icon}" width="8" height="8"><img src="${divider}" width="600" height="1"></td></tr></tbody></table>
    <img src="${tiny}" width="1" height="1"><img src="${known}" width="25" height="25"><img src="${transparent}" style="width: 2px; height: 1px">`;
  const render = (id: string, imagesOn = true, privacy = false, source: string | null = html) => act(async () => root.render(
    <RemoteImagesContext.Provider value={imagesOn}>
      <PrivacyContext.Provider value={{ on: privacy, revealed: new Set(), toggle() {} }}>
        <ReaderContent mail={{ id, html: source, body: "Plain-text newsletter", images: [{ src: logo, alt: "Logo" }, { src: known, alt: "" }, { src: tiny, alt: "", likelyTracking: true }] }}
          loadImages={async () => { throw new Error("cached metadata must not fetch"); }} />
      </PrivacyContext.Provider>
    </RemoteImagesContext.Provider>,
  ));
  const imageRequests = () => [...container.querySelectorAll("img[src]")].map((img) => img.getAttribute("src"));
  const reveal = () => [...container.querySelectorAll("button")].find((button) => button.textContent === "Show blocked images");
  try {
    await render("first");
    assert.deepEqual(imageRequests(), [logo, icon, divider]);
    assert.match(container.textContent!, /likely tracking images blocked/i);
    reveal()!.focus();
    assert.equal(dom.window.document.activeElement, reveal());
    await act(async () => reveal()!.click());
    assert.deepEqual(imageRequests(), [logo, icon, divider, tiny, known, transparent]);
    await render("first", false);
    assert.deepEqual(imageRequests(), []);
    assert.equal(reveal(), undefined);
    await render("first");
    assert.deepEqual(imageRequests(), [logo, icon, divider]);
    await act(async () => reveal()!.click());
    await render("first", true, true);
    assert.deepEqual(imageRequests(), [logo, icon, divider]);
    assert.equal(reveal(), undefined);
    await render("first");
    assert.deepEqual(imageRequests(), [logo, icon, divider]);
    await act(async () => reveal()!.click());
    await render("second");
    assert.deepEqual(imageRequests(), [logo, icon, divider]);
    await render("fallback", true, false, '<script>not reader content</script>');
    assert.deepEqual(imageRequests(), [logo]);
    await act(async () => reveal()!.click());
    assert.deepEqual(imageRequests(), [logo, known, tiny]);
    await render("legacy-fallback", true, false, `<form><img src="${logo}" width="1" height="1"></form>`);
    assert.deepEqual(imageRequests(), [], "cached gallery metadata must not bypass the HTML pixel evidence");
    await act(async () => reveal()!.click());
    assert.deepEqual(imageRequests(), [logo, known, tiny]);
    dom.window.CSSStyleSheet.prototype.replaceSync = function () {};
    await render("styled-fallback", true, false, `<style>p{color:red}</style>${html}`);
    const styledFallback = container.querySelector(".formatted-mail-fallback");
    assert.match(styledFallback!.textContent!, /Plain-text newsletter/);
    assert.deepEqual(imageRequests(), [logo], "scoped-style failure keeps cached ordinary images, but not trackers");
    await render("styled-fallback", false, false, `<style>p{color:red}</style>${html}`);
    assert.deepEqual(imageRequests(), []);
    await render("tracker-only", true, false, `<img src="${tiny}" width="1" height="1">`);
    assert.match(container.querySelector(".message-body")!.textContent!, /Plain-text newsletter/);
    assert.deepEqual(imageRequests(), [logo]);
    await act(async () => reveal()!.click());
    assert.deepEqual(imageRequests(), [logo, known, tiny]);
    assert.match(container.querySelector(".message-body")!.textContent!, /Plain-text newsletter/);
    await act(async () => [...container.querySelectorAll("button")].find(b => b.textContent === "Hide tracking images")!.click());
    assert.ok(!imageRequests().includes(tiny));
    assert.match(container.querySelector(".message-body")!.textContent!, /Plain-text newsletter/);
  } finally {
    await act(async () => root.unmount());
    dom.window.close();
  }
});

test("reader uses bounded paragraphs without altering links, indentation or address masking", () => {
  const text = "\r\n\r\nHello\r\n \r\n\t\r\n\u00a0\r\n  Read https://example.com/report\r\nSecond line\r\n\r\n\r\n";
  const html = renderToStaticMarkup(<MessageText text={text} />);
  assert.equal((html.match(/<p>/g) || []).length, 2);
  assert.ok(html.startsWith("<p>Hello</p><p>  Read <a "));
  assert.ok(html.includes("</a>\nSecond line</p>"));
  assert.equal(text.includes("\r\n \r\n\t\r\n"), true);
  const hidden = renderToStaticMarkup(<PrivacyContext.Provider value={{ on: true, revealed: new Set(), toggle() {} }}>
    <MessageText text={"Contact alice@example.com\n\n\nhttps://example.com/?to=alice%40example.com"} />
  </PrivacyContext.Provider>);
  assert.ok(hidden.includes('class="address veiled"'));
  assert.ok(!hidden.includes("<a "));
  assert.equal(renderToStaticMarkup(<MessageText text={"\n \n\t\n"} />), "");
});

test("image sources reject credentials, local hosts, unsupported schemes and malformed URLs", () => {
  for (const src of ["http://example.com/a", "//example.com/a", "/api/state", "javascript:alert(1)",
    "data:image/svg+xml,<svg/>", "cid:photo", "https://localhost/a", "https://127.0.0.1/a",
    "https://[::1]/a", "https://10.0.0.1/a", "https://2130706433/a", "https://mail.local/a",
    "https://mail.internal/a", "https://user:secret@example.com/a", "https://example.com:32145/a",
    "https://example.com\\a", "https://example.com/a\n", "https://example.com/" + "x".repeat(2048)]) {
    assert.equal(imageSource(src), null, src);
  }
  assert.equal(imageSource("HTTPS://images.example.com/a?x=1&y=2"), "https://images.example.com/a?x=1&y=2");
});

test("mounted reader loads images from the toolbar preference, retries failures and resets on message change", async () => {
  const dom = new JSDOM("<!doctype html><div id='root'></div>");
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  const previousDocument = Object.getOwnPropertyDescriptor(globalThis, "document");
  Object.defineProperty(globalThis, "window", { configurable: true, value: dom.window });
  Object.defineProperty(globalThis, "document", { configurable: true, value: dom.window.document });
  const actGlobal = globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean };
  actGlobal.IS_REACT_ACT_ENVIRONMENT = true;
  const container = dom.window.document.getElementById("root")!;
  const root = createRoot(container);
  let calls: string[] = [];
  let resolve!: (result: { images: MailImage[] }) => void;
  let reject!: (error: Error) => void;
  const loadImages = (id: string) => {
    calls.push(id);
    return new Promise<{ images: MailImage[] }>((yes, no) => { resolve = yes; reject = no; });
  };
  const render = async (id: string, images?: MailImage[], privacy = true, on = true) => {
    await act(async () => root.render(<RemoteImagesContext.Provider value={on}>
      <PrivacyContext.Provider value={{ on: privacy, names: ["Alice Example"], revealed: new Set(), toggle() {} }}>
        <MessageImages mail={{ id, images }} loadImages={loadImages} />
      </PrivacyContext.Provider></RemoteImagesContext.Provider>));
  };
  const button = (text: string) => [...container.querySelectorAll<HTMLButtonElement>("button")].find((node) => node.textContent === text);
  try {
    await render("a:1");
    assert.deepEqual(calls, ["a:1"], "images load without an in-message control");
    assert.equal(button("Show images"), undefined);
    assert.ok(!container.textContent?.includes("Remote images can tell"), "no consent banner");
    assert.equal(container.querySelector("img"), null);
    await act(async () => resolve({ images: [image, { src: "https://localhost/private", alt: "unsafe" }] }));
    const img = container.querySelector("img")!;
    assert.equal(container.querySelectorAll("img").length, 1);
    assert.equal(img.getAttribute("src"), image.src);
    assert.equal(img.getAttribute("referrerpolicy"), "no-referrer");
    assert.ok(!img.alt.includes("alice@example.com"));
    await act(async () => img.dispatchEvent(new dom.window.Event("load")));
    assert.ok(!container.textContent?.includes("Loading image 1"));
    await act(async () => img.dispatchEvent(new dom.window.Event("error")));
    assert.equal(container.querySelector("img"), null);
    assert.ok(container.textContent?.includes("Image 1 could not be loaded."));
    await render("a:1", undefined, true, false);
    assert.equal(container.querySelector("img"), null, "turning images off hides them");
    assert.ok(!container.textContent?.includes("could not be loaded"));

    calls = [];
    await render("a:2");
    const oldResolve = resolve;
    await render("b:1");
    await act(async () => oldResolve({ images: [image] }));
    assert.equal(container.querySelector("img"), null, "a late response cannot fill another message");
    assert.deepEqual(calls, ["a:2", "b:1"]);
    await act(async () => reject(new Error("offline")));
    assert.ok(container.textContent?.includes("Images could not be loaded."));
    await act(async () => button("Try images again")!.click());
    await act(async () => resolve({ images: [] }));
    assert.equal(container.querySelector("img"), null);
    assert.ok(!container.textContent?.includes("No supported remote images"), "an empty result stays quiet");

    await render("pending");
    const pending = resolve;
    await render("pending", undefined, true, false);
    await act(async () => pending({ images: [image] }));
    assert.equal(container.querySelector("img"), null, "turning images off cancels a pending load");

    calls = [];
    const privateImages = [image, { src: "https://images.example.com/?to=alice%2540example.com", alt: "Alice Example" },
      { src: "https://images.example.com/Alice+Example.png", alt: "alice@example.com" }];
    await render("cached", privateImages);
    assert.equal(container.querySelectorAll("img").length, 1);
    assert.ok(container.textContent?.includes("Image unavailable while personal information is hidden"));
    for (const token of ["alice", "Alice", "Example", "%2540"])
      assert.ok(!container.innerHTML.includes(token), token);
    await act(async () => container.querySelector("img")!.dispatchEvent(new dom.window.Event("load")));
    assert.ok(!container.innerHTML.includes("alice@example.com"), "loaded captions stay masked");
    await render("cached", privateImages, false);
    assert.equal(container.querySelectorAll("img").length, 3);
    await render("cached", privateImages, true);
    assert.equal(container.querySelectorAll("img").length, 1, "privacy still suppresses private image sources");
    assert.deepEqual(calls, [], "cached metadata needs no request");
    await render("empty", []);
    assert.deepEqual(calls, []);
    assert.equal(container.querySelector("img"), null);
  } finally {
    await act(async () => root.unmount());
    dom.window.close();
    if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
    else Reflect.deleteProperty(globalThis, "window");
    if (previousDocument) Object.defineProperty(globalThis, "document", previousDocument);
    else Reflect.deleteProperty(globalThis, "document");
    delete actGlobal.IS_REACT_ACT_ENVIRONMENT;
  }
});

test("formatted reader recovery keeps text on failure, ignores late content and follows the image preference", async () => {
  const dom = new JSDOM("<!doctype html><div id='root'></div>");
  const descriptors = new Map(["window", "document", "IS_REACT_ACT_ENVIRONMENT"].map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  Object.defineProperty(globalThis, "window", { configurable: true, value: dom.window });
  Object.defineProperty(globalThis, "document", { configurable: true, value: dom.window.document });
  Object.defineProperty(globalThis, "IS_REACT_ACT_ENVIRONMENT", { configurable: true, value: true });
  const { ReaderContent } = await import("./mail/MessageContent");
  const container = dom.window.document.getElementById("root")!;
  const root = createRoot(container);
  let resolve!: (result: ContentResult) => void;
  let reject!: (error: Error) => void;
  const requested: string[] = [];
  let metadataCalls = 0;
  const loadContent = (id: string) => {
    requested.push(id);
    return new Promise<ContentResult>((yes, no) => { resolve = yes; reject = no; });
  };
  const render = async (id: string, privacy = false, html?: string | null, images?: MailImage[], on = true) => {
    await act(async () => root.render(<RemoteImagesContext.Provider value={on}><PrivacyContext.Provider value={{ on: privacy, revealed: new Set(), toggle() {} }}>
      <ReaderContent mail={{ id, html, images, body: "Cached readable text", attachments: html === null ? [] : undefined }} loadContent={loadContent}
        loadImages={async () => { metadataCalls++; return { images: [image] }; }} />
    </PrivacyContext.Provider></RemoteImagesContext.Provider>));
  };
  const button = (text: string) => [...container.querySelectorAll<HTMLButtonElement>("button")].find((node) => node.textContent === text)!;
  try {
    await render("old");
    assert.deepEqual(requested, ["old"]); assert.equal(metadataCalls, 0);
    assert.ok(container.textContent?.includes("Cached readable text"));
    assert.equal(container.querySelector("img"), null);
    await act(async () => reject(new Error("offline")));
    assert.ok(container.textContent?.includes("Formatted email is unavailable"));
    await act(async () => button("Retry formatted email").click());
    const oldResolve = resolve;
    await render("new", false, null, []);
    await act(async () => oldResolve({ html: "<h2>Old private content</h2>", images: [image] }));
    assert.ok(!container.textContent?.includes("Old private content"));
    assert.deepEqual(requested, ["old", "old"], "null HTML does not refetch");
    await render("formatted");
    await act(async () => resolve({ html: `<table><tbody><tr><td>Formatted text<img src="${image.src}" alt="Photo"></td></tr></tbody></table>`, images: [image] }));
    assert.ok(container.querySelector("table"));
    assert.equal(container.querySelectorAll("img").length, 1, "formatted images load by default");
    assert.equal(metadataCalls, 0);
    await render("formatted", true);
    assert.equal(container.querySelectorAll("img").length, 1, "privacy keeps public images");
    await render("formatted", true, undefined, undefined, false);
    assert.equal(container.querySelector("img"), null, "the toolbar preference hides images");
    assert.ok(container.querySelector(".formatted-mail-image-placeholder"));
    await render("formatted", false);
    assert.equal(container.querySelectorAll("img").length, 1);
    await render("empty-after-retry", false, undefined, []);
    await act(async () => reject(new Error("offline")));
    assert.equal(container.querySelector('[aria-label="Attachments"]'), null, "unknown attachments add no empty block");
    await act(async () => button("Retry formatted email").click());
    await act(async () => resolve({ html: null, images: [], attachments: [] }));
    assert.equal(container.querySelector('[aria-label="Attachments"]'), null);
    assert.equal(metadataCalls, 0, "formatted and known-empty mail never ask the provider for image metadata");
  } finally {
    await act(async () => root.unmount()); dom.window.close();
    for (const [key, descriptor] of descriptors) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor); else Reflect.deleteProperty(globalThis, key);
    }
  }
});

test("cached images show after formatting recovery fails, and empty HTML may fetch gallery metadata", async () => {
  const dom = new JSDOM("<!doctype html><div id='root'></div>");
  const descriptors = new Map(["window", "document", "IS_REACT_ACT_ENVIRONMENT"].map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  Object.defineProperty(globalThis, "window", { configurable: true, value: dom.window });
  Object.defineProperty(globalThis, "document", { configurable: true, value: dom.window.document });
  Object.defineProperty(globalThis, "IS_REACT_ACT_ENVIRONMENT", { configurable: true, value: true });
  const container = dom.window.document.getElementById("root")!;
  const root = createRoot(container);
  let metadataCalls = 0;
  try {
    await act(async () => root.render(<ReaderContent mail={{ id: "failed", images: [image], body: "Cached text" }}
      loadContent={async () => { throw new Error("offline"); }} loadImages={async () => { metadataCalls++; return { images: [] }; }} />));
    assert.ok(container.textContent?.includes("Formatted email is unavailable"));
    assert.equal(container.querySelectorAll(".message-images figure img").length, 1, "cached gallery shows beside the text");
    assert.equal(metadataCalls, 0);
    await act(async () => root.render(<ReaderContent mail={{ id: "empty", html: "<p>&nbsp;</p>", attachments: [], body: "Cached text" }}
      loadImages={async () => { metadataCalls++; return { images: [image] }; }} />));
    assert.equal(metadataCalls, 1, "HTML without text or images uses the gallery path");
    assert.equal(container.querySelectorAll(".message-images figure img").length, 1);
    await act(async () => root.render(<ReaderContent mail={{ id: "rejected", html: "<script>discard</script>", attachments: [], body: "Cached text" }}
      loadImages={async () => { metadataCalls++; return { images: [image] }; }} />));
    assert.equal(metadataCalls, 2, "HTML the formatter rejects uses the gallery path");
    assert.equal(container.querySelectorAll(".message-images figure img").length, 1);
  } finally {
    await act(async () => root.unmount()); dom.window.close();
    for (const [key, descriptor] of descriptors) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor); else Reflect.deleteProperty(globalThis, key);
    }
  }
});

test("fallback image metadata keeps truncated private tokens out of alt and loaded captions", async (t) => {
  const dom = new JSDOM("<!doctype html><div id='root'></div>");
  const descriptors = new Map(["window", "document", "IS_REACT_ACT_ENVIRONMENT"].map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  Object.defineProperty(globalThis, "window", { configurable: true, value: dom.window });
  Object.defineProperty(globalThis, "document", { configurable: true, value: dom.window.document });
  Object.defineProperty(globalThis, "IS_REACT_ACT_ENVIRONMENT", { configurable: true, value: true });
  const container = dom.window.document.getElementById("root")!;
  const root = createRoot(container);
  const toggled: string[] = [];
  const render = async (id: string, alt: string, privacy: boolean, revealed = new Set<string>(), on = true) => {
    await act(async () => root.render(<RemoteImagesContext.Provider value={on}>
      <PrivacyContext.Provider value={{ on: privacy, names: ["Nora Lane"], revealed, toggle: (key) => { toggled.push(key); } }}>
        <MessageImages mail={{ id, html: null, images: [{ ...image, alt }] }}
          loadImages={async () => { throw new Error("cached metadata must not fetch"); }} />
      </PrivacyContext.Provider></RemoteImagesContext.Provider>));
  };
  const load = async () => { await act(async () => container.querySelector("img")!.dispatchEvent(new dom.window.Event("load"))); };
  try {
    const descriptions = [
      ["address", ("x".repeat(490) + " reader@example.com").slice(0, 500)],
      ["name", ("x".repeat(497) + " Nora Lane").slice(0, 500)],
      ["UTF-16 name", ("😀".repeat(248) + " Nora Lane").slice(0, 500)],
      ["public at boundary", "p".repeat(500)],
      ["over boundary", "x".repeat(497) + " Nora Lane"],
    ];
    for (const [label, description] of descriptions) {
      for (const target of ["alt", "loaded caption"]) {
        await t.test(`${label}: ${target}`, async () => {
          const id = `${label}:${target}`;
          await render(id, description, false);
          assert.equal(container.querySelector("img")?.alt, description, "privacy off preserves metadata");
          await load();
          assert.equal(container.querySelector("figcaption")?.textContent, description);
          await render(id, description, true);
          if (target === "loaded caption") await load();
          assert.equal(target === "alt" ? container.querySelector("img")?.alt : container.querySelector("figcaption")?.textContent,
            "Image 1", "uncertain metadata uses a safe description");
          assert.ok(!container.innerHTML.includes(description), "raw metadata is absent from DOM");
          await render(id, description, true, new Set(), false);
          assert.equal(container.querySelector("img"), null, "the toolbar preference hides images");
        });
      }
    }
    await t.test("short private descriptions remain masked and explicitly revealable", async () => {
      const description = "Photo for Nora Lane and reader@example.com";
      await render("short-private", description, true);
      assert.equal(container.querySelector("img")?.alt, "Photo for •••••••• and ••••••••");
      await load();
      const caption = container.querySelector("figcaption")!;
      assert.equal(caption.textContent, "Photo for  and ");
      const reveal = caption.querySelector<HTMLElement>('[aria-label="Reveal hidden name"]')!;
      assert.equal(reveal.tabIndex, 0);
      await act(async () => reveal.dispatchEvent(new dom.window.KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
      assert.deepEqual(toggled, ["nora lane"]);
      await render("short-private", description, true, new Set(toggled));
      assert.equal(caption.textContent, "Photo for Nora Lane and ");
      assert.equal(container.querySelector("img")?.alt, "Photo for •••••••• and ••••••••", "caption reveal does not reveal alt");
    });
    await t.test("short public descriptions remain readable", async () => {
      await render("short-public", "Public landscape", true);
      assert.equal(container.querySelector("img")?.alt, "Public landscape");
      await load();
      assert.equal(container.querySelector("figcaption")?.textContent, "Public landscape");
    });
  } finally {
    await act(async () => root.unmount()); dom.window.close();
    for (const [key, descriptor] of descriptors) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor); else Reflect.deleteProperty(globalThis, key);
    }
  }
});

test("reader content carries no in-message image control and keeps attachment states", () => {
  for (const [name, html, images] of [
    ["known plain text", null, []],
    ["known HTML without images", "<p>Text</p>", []],
    ["HTML image despite empty extracted metadata", `<p>Text<img src="${image.src}"></p>`, []],
    ["unknown HTML", undefined, []],
    ["unknown image metadata", null, undefined],
  ] as const) {
    const markup = renderToStaticMarkup(<ReaderContent mail={{ id: name, html, images: images ? [...images] : undefined, attachments: [], body: "Cached text" }}
      loadContent={async () => ({ html: null, images: [], attachments: [] })} loadImages={async () => ({ images: [] })} />);
    assert.ok(!markup.includes("image-controls"), name);
    assert.ok(!markup.includes("Show images"), name);
    assert.ok(!markup.includes('aria-label="Attachments"'), name);
    assert.ok(markup.includes("Cached text") || markup.includes("Text"), name);
  }
  const unknown = renderToStaticMarkup(<ReaderContent mail={{ id: "unknown", html: null }}
    loadContent={async () => { throw Error("synthetic"); }} loadImages={async () => ({ images: [] })} />);
  assert.ok(!unknown.includes('aria-label="Attachments"'), "unknown attachments add no empty block");
});
