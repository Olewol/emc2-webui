import { test } from "node:test";
import assert from "node:assert/strict";
import { renderToStaticMarkup } from "react-dom/server";
import { act, type ComponentProps, type ReactNode } from "react";
import { Window as DOMWindow } from "happy-dom";
import { App } from "./App";
import { FALLBACK_DISMISS_KEY } from "./shell/CredentialFallbackNotice";
import { AccountSetupDialog } from "./dialogs/ConnectDialog";
import { SettingsPage } from "./settings/SettingsPage";
import { defaults } from "./interaction";
import { defaultAppearance } from "./appearance";
import { PrivacyContext } from "./ui/Privacy";
import type { Provider, State } from "../shared/types";

const state: State = {
  accounts: [], messages: [], labels: [], rules: [], googleConfigured: false,
  googleClientId: null, jevConfigured: false, jevProvider: "typesafe",
  lastSync: null, syncing: false,
};
const settings = (googleConfigured: boolean, desktop?: unknown, googleSignInOnDesktopOnly?: true) => {
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  const previousLocation = Object.getOwnPropertyDescriptor(globalThis, "location");
  globalThis.window = { desktop } as unknown as Window & typeof globalThis;
  globalThis.location = { origin: "http://127.0.0.1:3001" } as Location;
  try {
    // Render the sections used by onboarding and storage-copy assertions.
    return (["accounts", "connection", "about"] as const).map((section) => renderToStaticMarkup(<SettingsPage
    state={{ ...state, googleConfigured, googleSignInOnDesktopOnly }} busy={false} api={async <T,>() => ({} as T)}
    perform={async () => {}} onConnectAccount={() => {}} onNotice={() => {}}
    windowSide="left" onWindowSide={() => {}}
    interaction={defaults} onInteraction={() => {}}
    section={section} appearance={defaultAppearance} scheme="dark" onAppearance={() => true}
    />)).join("");
  } finally {
    for (const [key, descriptor] of [["window", previousWindow], ["location", previousLocation]] as const) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else Reflect.deleteProperty(globalThis, key);
    }
  }
};
const noopApi = async <T,>() => ({} as T);
type SignInOptions = Pick<ComponentProps<typeof AccountSetupDialog>, "googleSignInOnDesktopOnly" | "microsoftConfigured">;
function credentialDialog(provider: Exclude<Provider, "gmail" | "microsoft">, busy: boolean,
  props: Partial<Pick<ComponentProps<typeof AccountSetupDialog>, "onConnect" | "onClose" | "onStep">> = {}) {
  return <AccountSetupDialog setup={{ page: "credentials", provider, email: "", back: "choose" }}
    api={noopApi} busy={busy} googleConfigured={false}
    onStep={() => {}} onClose={() => {}} onConnect={async () => {}} {...props} />;
}
const form = (provider: Exclude<Provider, "gmail" | "microsoft">, busy = false) => renderToStaticMarkup(credentialDialog(provider, busy));
const chooser = (googleConfigured: boolean, options: SignInOptions = {}) => renderToStaticMarkup(
  <AccountSetupDialog setup={{ page: "choose", email: "" }} api={noopApi}
    busy={false} googleConfigured={googleConfigured} onStep={() => {}} onClose={() => {}} onConnect={async () => {}} {...options} />,
);

test("unconfigured Google sign-in is not offered and account onboarding stays separate from developer setup", () => {
  const html = settings(false);
  assert.doesNotMatch(html, /<button class="action">Continue with Google/);
  assert.doesNotMatch(chooser(false), /<button class="action">Continue with Google/);
  assert.match(html, /Connect account/);
  assert.match(html, /<details[^>]*><summary>Google setup and sorting keys<\/summary>/);
});
test("configured Google sign-in is offered", () => {
  const html = chooser(true);
  assert.match(html, /<button class="action">Continue with Google/);
  assert.ok(!html.includes('href="/api/oauth/google'), "sign-in starts through the authenticated start route");
  assert.doesNotMatch(settings(true), /<button class="action">Continue with Google/);
});
test("desktop phone settings direct Google sign-in to the desktop without hiding app-password onboarding", () => {
  const html = settings(true, undefined, true);
  assert.doesNotMatch(html, /Continue with Google|Open Google Cloud/);
  const providerHtml = chooser(true, { googleSignInOnDesktopOnly: true });
  assert.doesNotMatch(providerHtml, /Continue with Google/);
  assert.match(providerHtml, /Google sign-in is available on the desktop/);
  assert.match(providerHtml, /Use app password/);
});
test("Gmail app password form explains Workspace and policy limits without server fields", () => {
  const html = form("gmail-imap");
  assert.match(html, /Connect Gmail/);
  assert.match(html, /2-Step Verification/);
  assert.match(html, /Workspace/);
  assert.match(html, /account.*admin policy/);
  assert.match(html, /https:\/\/support.google.com\/accounts\/answer\/185833/);
  assert.ok(!html.includes('name="imapHost"'));
  assert.ok(!html.includes('name="username"'));
  assert.ok(!html.includes('type="text" name="password"'));
});
test("known providers have official password help and only custom IMAP exposes servers", () => {
  for (const provider of ["icloud", "fastmail", "yahoo"] as const) {
    const html = form(provider);
    assert.match(html, /<a [^>]*href="https:\/\//);
    assert.ok(!html.includes('name="imapHost"'));
  }
  assert.match(form("imap"), /name="imapHost"/);
  assert.match(form("imap"), /name="smtpHost"/);
});
test("busy connection form prevents another submission", () => {
  assert.match(form("gmail-imap", true), /<button[^>]*disabled=""[^>]*>Wait for the current action<\/button>/);
});

const deferred = <T,>() => {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
};

async function withDOM(run: (ui: {
  container: HTMLDivElement;
  render: (node: ReactNode) => Promise<void>;
}) => Promise<void>) {
  const dom = new DOMWindow({
    url: "http://localhost/",
    settings: {
      enableJavaScriptEvaluation: false,
      disableJavaScriptFileLoading: true,
      disableCSSFileLoading: true,
      enableImageFileLoading: false,
      navigation: {
        disableMainFrameNavigation: true,
        disableChildFrameNavigation: true,
        disableChildPageNavigation: true,
      },
    },
  });
  const globals: Record<string, unknown> = {
    window: dom, document: dom.document, location: dom.location,
    history: dom.history, localStorage: dom.localStorage, sessionStorage: dom.sessionStorage,
    HTMLElement: dom.HTMLElement, FormData: dom.FormData,
    requestAnimationFrame: dom.requestAnimationFrame.bind(dom),
    cancelAnimationFrame: dom.cancelAnimationFrame.bind(dom),
    IS_REACT_ACT_ENVIRONMENT: true,
    fetch: async () => { throw new Error("Unexpected fetch in DOM test"); },
  };
  const previous = new Map(Object.keys(globals).map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  for (const [key, value] of Object.entries(globals)) {
    Object.defineProperty(globalThis, key, { configurable: true, writable: true, value });
  }
  dom.fetch = async () => { throw new Error("Unexpected window fetch in DOM test"); };
  const { createRoot } = await import("react-dom/client");
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  try {
    await run({ container, render: async (node) => { await act(async () => root.render(node)); } });
  } finally {
    try {
      await act(async () => root.unmount());
      container.remove();
      await dom.happyDOM.close();
    } finally {
      for (const [key, descriptor] of previous) {
        if (descriptor) Object.defineProperty(globalThis, key, descriptor);
        else Reflect.deleteProperty(globalThis, key);
      }
    }
  }
}

function element<T extends HTMLElement>(container: HTMLElement, selector: string): T {
  const found = container.querySelector<T>(selector);
  assert.ok(found, `Expected ${selector}`);
  return found;
}
const details = {
  email: "person@example.test", password: "synthetic-wrong-password",
  username: "synthetic-user", imapHost: "imap.example.test",
  smtpHost: "smtp.example.test", imapPort: "1993", smtpPort: "587",
};
async function fill(container: HTMLElement) {
  for (const [name, value] of Object.entries(details)) {
    const input = container.querySelector<HTMLInputElement | HTMLSelectElement>(`[name="${name}"]`);
    if (input && name !== "email") input.value = value;
  }
  await setEmail(emailField(container), details.email);
}
function assertDetails(container: HTMLElement) {
  for (const [name, value] of Object.entries(details)) {
    const input = container.querySelector<HTMLInputElement | HTMLSelectElement>(`[name="${name}"]`);
    if (input) assert.equal(input.value, value, `${name} retained`);
  }
  assert.equal(element<HTMLInputElement>(container, '[name="email"]').value, details.email);
  assert.equal(element<HTMLInputElement>(container, '[name="password"]').value, details.password);
}
function submit(container: HTMLElement) {
  element<HTMLFormElement>(container, "form").dispatchEvent(new window.Event("submit", { bubbles: true, cancelable: true }));
}
async function attemptDismissal(container: HTMLElement) {
  await act(async () => {
    element<HTMLButtonElement>(container, '[aria-label="Close dialog"]').click();
    const back = element<HTMLButtonElement>(container, '.form-actions button[type="button"]');
    assert.equal(back.disabled, true);
    back.click();
    window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  });
}

function mockApp(connection = Promise.resolve(new Response("{}")), googleConfigured = true, options: SignInOptions = {}) {
  let connected: ((error: string | null) => void) | undefined;
  const calls: string[] = [];
  const connectInputs: unknown[] = [];
  window.desktop = {
    platform: "darwin", materials: false, oauthUrl: "/api/oauth/google", windowCommand: () => {},
    onWindowState: () => () => {}, onMailChanged: () => () => {},
    onNavigation: () => () => {},
    onAccountConnected: (callback) => { connected = callback; return () => { connected = undefined; }; },
  };
  globalThis.fetch = async (url, init) => {
    const path = String(url);
    calls.push(`${init?.method} ${path}`);
    if (path === "/api/outbox") return Response.json([]);
    if (path === "/api/state") return new Response(JSON.stringify({ ...state, syncing: true, googleConfigured, ...options, csrf: "synthetic-csrf" }));
    if (path === "/api/oauth/microsoft/start" && init?.method === "POST") return Response.json({ url: "/api/oauth/microsoft" });
    if (path === "/api/sync") return new Response('{"errors":[]}');
    if (path === "/api/accounts/imap" && init?.method === "POST") {
      connectInputs.push(JSON.parse(String(init.body)));
      return connection;
    }
    throw new Error(`Unexpected API request: ${path}`);
  };
  return {
    calls,
    connectInputs,
    googleConnected: async () => {
      assert.ok(connected, "App registered the actual desktop callback");
      await act(async () => connected!(null));
      assert.ok(calls.includes("GET /api/state"), "callback refreshed server-scheduled sync state");
    },
  };
}
function buttonWithText(container: HTMLElement, text: string) {
  const button = [...container.querySelectorAll<HTMLButtonElement>("button")].find((item) => item.textContent?.trim() === text);
  assert.ok(button, `Expected button: ${text}`);
  return button;
}
const emailField = (container: HTMLElement) => element<HTMLInputElement>(container, '[name="email"]');
const setEmail = (input: HTMLInputElement, value: string) => act(async () => {
  Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, "value")!.set!.call(input, value);
  input.dispatchEvent(new window.Event("input", { bubbles: true }));
});

async function openSetup(container: HTMLElement) {
  if (!container.querySelector(".empty button")) {
    const inbox = [...container.querySelectorAll<HTMLButtonElement>(".sidebar button")].find((button) => button.textContent?.trim().startsWith("Inbox"));
    assert.ok(inbox);
    await act(async () => inbox.click());
  }
  await act(async () => element<HTMLButtonElement>(container, ".empty button").click());
  assert.equal(element(container, '[role="dialog"]').getAttribute("aria-label"), "Connect account");
  assert.equal(document.activeElement, emailField(container));
}
async function openChooser(container: HTMLElement) {
  await openSetup(container);
  await act(async () => buttonWithText(container, "Choose provider").click());
}
async function choose(container: HTMLElement, provider: "icloud" | "imap") {
  const row = [...container.querySelectorAll<HTMLElement>(".provider-row")]
    .find((item) => item.querySelector(`.provider-icon.${provider}`));
  assert.ok(row);
  await act(async () => element<HTMLButtonElement>(row, "button").click());
  await fill(container);
}

test("closing account setup returns focus to its Settings opener after changing steps", async () => withDOM(async ({ container, render }) => {
  mockApp();
  await render(<App />);
  await act(async () => element<HTMLButtonElement>(container, '[aria-label="Settings"]').click());
  await act(async () => buttonWithText(element(container, ".settings-navigation"), "Accounts").click());
  const opener = buttonWithText(element(container, ".settings"), "Connect account");
  const start = () => act(async () => { opener.focus(); opener.click(); });
  await start();
  await act(async () => buttonWithText(container, "Choose provider").click());
  await act(async () => window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
  assert.ok(document.activeElement === opener, "Escape restores the original opener from the chooser");

  await start();
  await act(async () => buttonWithText(container, "Choose provider").click());
  await act(async () => buttonWithText(container, "Enter server settings").click());
  assert.equal(document.activeElement, emailField(container));
  await act(async () => buttonWithText(container, "Back").click());
  await act(async () => buttonWithText(container, "Back").click());
  assert.equal(document.activeElement, emailField(container));
  await act(async () => element<HTMLButtonElement>(container, '[aria-label="Connect account"] [aria-label="Close dialog"]').click());
  assert.ok(document.activeElement === opener, "Close restores the original opener after Back");
}));

test("Privacy hides retained email through setup steps until the user focuses the field", async () => withDOM(async ({ container, render }) => {
  localStorage.setItem("privacy", "on");
  const api = mockApp();
  await render(<App />);
  if (!container.querySelector(".empty button")) {
    const inbox = [...container.querySelectorAll<HTMLButtonElement>(".sidebar button")].find((button) => button.textContent?.trim().startsWith("Inbox"));
    assert.ok(inbox);
    await act(async () => inbox.click());
  }
  await act(async () => element<HTMLButtonElement>(container, ".empty button").click());
  const email = "synthetic@icloud.com";
  const input = emailField(container);
  await act(async () => input.focus());
  await setEmail(input, email);
  await act(async () => submit(container));

  const assertHidden = () => {
    const field = emailField(container);
    assert.equal(field.value, "");
    assert.ok(document.activeElement !== field, "a step never automatically reveals its private email");
    assert.ok(!container.innerHTML.includes(email), "the hidden email is absent from DOM attributes and text");
    assert.equal(field.placeholder, "Hidden. Focus to edit.");
  };
  assertHidden();
  await act(async () => buttonWithText(container, "Back").click());
  assertHidden();
  await act(async () => emailField(container).focus());
  assert.equal(emailField(container).value, email);
  await act(async () => emailField(container).blur());
  assertHidden();

  await act(async () => submit(container));
  assertHidden();
  element<HTMLInputElement>(container, '[name="password"]').value = "synthetic-password";
  await act(async () => submit(container));
  assert.deepEqual(api.connectInputs, [{ provider: "icloud", email, password: "synthetic-password" }]);
}));

for (const page of ["address", "credentials"] as const) {
  test(`Privacy rejects a malformed retained email on the ${page} step`, async () => withDOM(async ({ container, render }) => {
    const submissions: unknown[] = [];
    await render(<PrivacyContext.Provider value={{ on: true, revealed: new Set(), toggle() {} }}>
      <AccountSetupDialog setup={page === "address" ? { page, email: "" } : { page, provider: "icloud", email: "", back: "address" }}
        api={noopApi} googleConfigured={false} busy={false} onClose={() => {}}
        onStep={(step) => { submissions.push(step); }} onConnect={async (details) => { submissions.push(details); }} />
    </PrivacyContext.Provider>);
    const input = emailField(container);
    await act(async () => input.focus());
    await setEmail(input, "synthetic@icloud..com");
    assert.equal(input.validity.typeMismatch, true);
    await act(async () => input.blur());
    assert.equal(input.value, "");
    if (page === "credentials") element<HTMLInputElement>(container, '[name="password"]').value = "synthetic-password";
    await act(async () => element<HTMLFormElement>(container, "form").requestSubmit());
    assert.equal(submissions.length, 0, "malformed masked email was submitted");
    assert.match(element(container, '[role="alert"]').textContent ?? "", /valid email address/i);
    assert.equal(input.value, "", "validation does not reveal the email");
    assert.ok(document.activeElement !== input, "validation leaves the private field unfocused");

    await act(async () => input.focus());
    const email = "synthetic@icloud.com";
    await setEmail(input, email);
    await act(async () => input.blur());
    await act(async () => element<HTMLFormElement>(container, "form").requestSubmit());
    assert.deepEqual(submissions, page === "address"
      ? [{ page: "credentials", email, provider: "icloud", back: "address" }]
      : [{ email, provider: "icloud", password: "synthetic-password" }]);
    assert.equal(input.value, "");
  }));
}

test("Settings opens email-first setup and a known alias prefills the provider form", async () => withDOM(async ({ container, render }) => {
  const api = mockApp();
  await render(<App />);
  await act(async () => element<HTMLButtonElement>(container, '[aria-label="Settings"]').click());
  await act(async () => buttonWithText(element(container, ".settings-navigation"), "Accounts").click());
  await act(async () => buttonWithText(element(container, ".settings"), "Connect account").click());
  assert.equal(document.activeElement, emailField(container));
  assert.equal(container.querySelector(".provider-row"), null);
  const email = "person@ME.COM";
  await setEmail(emailField(container), email);
  await act(async () => submit(element(container, '[aria-label="Connect account"]')));
  const dialog = element(container, '[aria-label="Connect iCloud Mail"]');
  assert.equal(emailField(dialog).value, email);
  assert.match(dialog.textContent!, /imap\.mail\.me\.com:993.*smtp\.mail\.me\.com:587/);
  assert.match(dialog.textContent!, /Generate an app password/);
  assert.ok(!api.calls.some((call) => call.startsWith("POST /api/accounts/")));
}));

for (const googleConfigured of [false, true]) {
  test(`known Gmail address offers the applicable methods (OAuth configured: ${googleConfigured})`, async () => withDOM(async ({ container, render }) => {
    const api = mockApp(undefined, googleConfigured);
    await render(<App />);
    await openSetup(container);
    const email = "person@googlemail.com";
    await setEmail(emailField(container), email);
    await act(async () => submit(container));
    const google = [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("Continue with Google"));
    assert.equal(!!google, googleConfigured);
    if (googleConfigured) await act(async () => buttonWithText(container, "Use app password").click());
    const dialog = element(container, '[aria-label="Connect Gmail"]');
    assert.equal(emailField(dialog).value, email);
    assert.match(dialog.textContent!, /2-Step Verification.*account and admin policy/);
    assert.match(dialog.textContent!, /imap\.gmail\.com:993.*smtp\.gmail\.com:465/);
    assert.equal(dialog.textContent!.includes("go back to sign in with Google"), googleConfigured);
    await act(async () => buttonWithText(dialog, "Back").click());
    if (googleConfigured) {
      assert.ok(buttonWithText(container, "Back").matches(".provider-actions .button"));
      assert.ok(buttonWithText(container, "Continue with Google"));
      await api.googleConnected();
      assert.equal(container.querySelector('[role="dialog"]'), null);
    } else assert.equal(emailField(container).value, email);
  }));
}

test("phone onboarding keeps Gmail OAuth desktop-only and offers app passwords", async () => withDOM(async ({ container, render }) => {
  mockApp(undefined, true, { googleSignInOnDesktopOnly: true });
  await render(<App />);
  await openSetup(container);
  await setEmail(emailField(container), "person@gmail.com");
  await act(async () => submit(container));
  const dialog = element(container, '[role="dialog"]');
  assert.match(dialog.textContent!, /Google sign-in is available on the desktop/);
  assert.doesNotMatch(dialog.textContent!, /Continue with Google|Sign in with Google in your browser/);
  await act(async () => buttonWithText(dialog, "Use app password").click());
  assert.equal(emailField(container).value, "person@gmail.com");
}));

test("known Outlook addresses offer configured Microsoft OAuth and preserve the manual fallback", async () => withDOM(async ({ container, render }) => {
  const api = mockApp(undefined, true, { microsoftConfigured: true });
  await render(<App />);
  await openSetup(container);
  const email = "person@OUTLOOK.COM";
  await setEmail(emailField(container), email);
  await act(async () => submit(container));
  let dialog = element(container, '[role="dialog"]');
  assert.match(dialog.textContent!, /This looks like an Outlook address/);
  assert.doesNotMatch(dialog.textContent!, /Continue with Google/);
  await act(async () => buttonWithText(dialog, "Back").click());
  assert.equal(emailField(container).value, email);
  await act(async () => buttonWithText(container, "Choose provider").click());
  assert.ok(buttonWithText(container, "Continue with Microsoft"));
  await act(async () => buttonWithText(container, "Enter server settings").click());
  assert.equal(emailField(container).value, email);
  await act(async () => buttonWithText(container, "Back").click());
  await act(async () => buttonWithText(container, "Back").click());
  await act(async () => submit(container));
  dialog = element(container, '[role="dialog"]');
  await act(async () => buttonWithText(dialog, "Continue with Microsoft").click());
  assert.ok(api.calls.includes("POST /api/oauth/microsoft/start"));
  await api.googleConnected();
  assert.equal(container.querySelector('[role="dialog"]'), null);
}));

test("paired phones can continue to manual setup with an Outlook address without offering OAuth", async () => withDOM(async ({ container, render }) => {
  const api = mockApp(undefined, true, { googleSignInOnDesktopOnly: true, microsoftConfigured: true });
  await render(<App />);
  await openSetup(container);
  const email = "person@outlook.com";
  await setEmail(emailField(container), email);
  await act(async () => submit(container));
  const dialog = element(container, '[role="dialog"]');
  const microsoftRow = element(dialog, ".provider-row:has(.provider-icon.microsoft)");
  assert.match(microsoftRow.textContent!, /Microsoft sign-in is available on the desktop\./);
  assert.equal(microsoftRow.querySelector("button"), null);
  assert.doesNotMatch(dialog.textContent!, /Continue with (Google|Microsoft)|Sign in with Microsoft in your browser/);
  await act(async () => buttonWithText(dialog, "Enter server settings").click());
  assert.equal(emailField(container).value, email);
  assert.ok(!api.calls.some(call => call.includes("/api/oauth/")));
}));

test("a known domain without a mailbox does not suggest a provider", async () => withDOM(async ({ container, render }) => {
  mockApp();
  await render(<App />);
  await openSetup(container);
  for (const address of ["gmail.com", "@gmail.com"]) {
    await setEmail(emailField(container), address);
    await act(async () => submit(container));
    assert.ok(buttonWithText(container, "Enter server settings"));
    await act(async () => buttonWithText(container, "Back").click());
  }
}));

test("unknown domains preserve the address across provider selection, manual setup, and a failed check", async () => withDOM(async ({ container, render }) => {
  const connection = deferred<Response>();
  const api = mockApp(connection.promise);
  await render(<App />);
  await openSetup(container);
  const email = "person@gmail.com.example.test";
  await setEmail(emailField(container), email);
  await act(async () => submit(container));
  const row = element(container, ".provider-row:has(.provider-icon.icloud)");
  assert.ok(buttonWithText(container, "Back").matches(".provider-actions .button"));
  await act(async () => element<HTMLButtonElement>(row, "button").click());
  assert.equal(emailField(container).value, email);
  await act(async () => buttonWithText(container, "Back").click());
  await act(async () => buttonWithText(container, "Back").click());
  assert.equal(emailField(container).value, email);
  await act(async () => buttonWithText(container, "Choose provider").click());
  await act(async () => buttonWithText(container, "Enter server settings").click());
  const dialog = element(container, '[aria-label="Connect Custom IMAP"]');
  assert.equal(emailField(dialog).value, email);
  assert.ok(buttonWithText(dialog, "Back").matches(".form-actions .button"));
  await fill(dialog);
  await setEmail(emailField(dialog), email);
  await act(async () => submit(dialog));
  assert.ok(api.calls.includes("POST /api/accounts/imap"));
  await act(async () => connection.resolve(Response.json({ error: "Synthetic outgoing server failure" }, { status: 400 })));
  assert.ok([...dialog.querySelectorAll('[role="alert"]')].some(alert => alert.textContent?.includes("Synthetic outgoing server failure")));
  assert.equal(emailField(dialog).value, email);
  assert.equal(element<HTMLInputElement>(dialog, '[name="smtpHost"]').value, details.smtpHost);
  assert.equal(element<HTMLInputElement>(dialog, '[name="password"]').value, details.password);
}));

test("Google callback dismisses the normal provider chooser", async () => withDOM(async ({ container, render }) => {
  const api = mockApp();
  await render(<App />);
  await act(async () => { const inbox = [...container.querySelectorAll<HTMLButtonElement>(".sidebar button")].find((button) => button.textContent?.trim().startsWith("Inbox")); inbox?.click(); });
  await openChooser(container);
  assert.ok([...container.querySelectorAll("button")].some((button) => button.textContent?.includes("Continue with Google")));
  // Fastmail and Yahoo carry bundled SVG marks now, not letter tiles.
  for (const provider of ["fastmail", "yahoo"]) {
    const icon = container.querySelector(`.provider-icon.${provider}`);
    assert.ok(icon?.querySelector("img"), `${provider} mark is a bundled image`);
    assert.equal(icon?.querySelector("b"), null, `${provider} shows no letter tile`);
  }
  await api.googleConnected();
  assert.equal(container.querySelector('[role="dialog"]'), null);
}));

for (const provider of ["icloud", "imap"] as const) {
  for (const pending of [false, true]) {
    test(`Google callback retains ${pending ? "pending" : "idle"} ${provider} form and input`, async () => withDOM(async ({ container, render }) => {
      const connection = deferred<Response>();
      const api = mockApp(connection.promise);
      await render(<App />);
  await act(async () => { const inbox = [...container.querySelectorAll<HTMLButtonElement>(".sidebar button")].find((button) => button.textContent?.trim().startsWith("Inbox")); inbox?.click(); });
      await openChooser(container);
      await choose(container, provider);
      const originalForm = element(container, "form");
      try {
        if (pending) await act(async () => { submit(container); submit(container); });
        await api.googleConnected();
        assert.equal(element(container, "form"), originalForm, "same form stays mounted");
        assertDetails(container);
        if (!pending) assert.equal(element<HTMLButtonElement>(container, '.form-actions button.button').disabled, false, "another account can connect during sync");
        if (pending) {
          assert.equal(element<HTMLButtonElement>(container, '.form-actions button.button').disabled, true);
          assert.match(originalForm.textContent!, /Checking connection/);
          await act(async () => submit(container));
          await attemptDismissal(container);
          assert.equal(originalForm.isConnected, false, "explicit dismissal releases the form while the check continues");
          assert.equal(container.querySelector('[role="dialog"]'), null);
          assert.equal(api.calls.filter((call) => call === "POST /api/accounts/imap").length, 1);
        }
      } finally {
        await act(async () => connection.resolve(new Response("{}")));
      }
    }));
  }
}

test("connection submission blocks duplicates, permits dismissal, and retains open-form errors for explicit retry", async () => withDOM(async ({ container, render }) => {
  const first = deferred<void>();
  const retry = deferred<void>();
  const inputs: unknown[] = [];
  let closed = 0, backed = 0, completed = 0;
  await render(credentialDialog("imap", false, {
    onClose: () => { closed++; }, onStep: () => { backed++; },
    onConnect: async (input) => {
      inputs.push(input);
      await (inputs.length === 1 ? first.promise : retry.promise);
      completed++;
    },
  }));
  await fill(container);
  try {
    await act(async () => { submit(container); submit(container); });
    await act(async () => submit(container));
    assert.equal(inputs.length, 1);
    assert.deepEqual(inputs[0], { ...details, provider: "imap", imapPort: 1993, smtpPort: 587 });
    assert.equal(element<HTMLButtonElement>(container, '.form-actions button.button').disabled, true);
    assert.match(container.textContent!, /Checking connection/);
    await attemptDismissal(container);
    assert.equal(closed, 2, "Close and Escape release the connection dialog while its request runs");
    assert.equal(backed, 0);
    await act(async () => first.reject(new Error("Synthetic authentication rejection")));
    assert.equal(element(container, '[role="alert"]').textContent, "Synthetic authentication rejection");
    assertDetails(container);
    assert.equal(element<HTMLButtonElement>(container, '.form-actions button.button').disabled, false);
    assert.equal(element<HTMLButtonElement>(container, '.form-actions button[type="button"]').disabled, false);
    element<HTMLInputElement>(container, '[name="password"]').value = "synthetic-corrected-password";
    await act(async () => submit(container));
    assert.equal(inputs.length, 2);
    assert.deepEqual(inputs[1], { ...details, password: "synthetic-corrected-password", provider: "imap", imapPort: 1993, smtpPort: 587 });
    assert.equal(container.querySelector('[role="alert"]'), null);
    await act(async () => retry.resolve());
    assert.equal(completed, 1);
    assert.equal(element<HTMLButtonElement>(container, '.form-actions button.button').disabled, false);
    await act(async () => element<HTMLButtonElement>(container, '[aria-label="Close dialog"]').click());
    assert.equal(closed, 3);
  } finally {
    await act(async () => { first.resolve(); retry.resolve(); });
  }
}));

test("initially busy connection rejects a dispatched submit and permits it when busy clears", async () => withDOM(async ({ container, render }) => {
  let submissions = 0;
  const onConnect = async () => { submissions++; };
  const view = (busy: boolean) => credentialDialog("icloud", busy, { onConnect });
  await render(view(true));
  await fill(container);
  await act(async () => submit(container));
  assert.equal(submissions, 0);
  assert.match(container.textContent!, /Wait for the current action/);
  assert.equal(element<HTMLButtonElement>(container, '.form-actions button.button').disabled, true);
  assert.equal(element<HTMLButtonElement>(container, '.form-actions button[type="button"]').disabled, true);
  await render(view(false));
  assertDetails(container);
  await act(async () => submit(container));
  assert.equal(submissions, 1);
}));

test("add-account footer reflects credential fallback mode", () => {
  const g = globalThis as { window?: unknown };
  const prior = g.window;
  try {
    g.window = undefined;
    assert.match(form("imap"), /Encrypted on this computer\./);
    g.window = { desktop: { credentialFallback: "linux-local" } };
    const html = form("imap");
    assert.doesNotMatch(html, /Encrypted on this computer/);
    assert.match(html, /local key \(file permissions only, weaker than system encryption\)/);
    const about = settings(true, { credentialFallback: "linux-local" });
    assert.doesNotMatch(about, /stored encrypted on this computer/);
    assert.match(about, /protected by a local key and file permissions only/);
    g.window = undefined;
    assert.match(settings(true), /Mail is stored encrypted on this computer/);
  } finally {
    g.window = prior;
  }
});

test("fallback warning collapses across mail and Settings and remains reopenable", async () => withDOM(async ({ container, render }) => {
  const api = mockApp();
  window.desktop!.platform = "linux";
  window.desktop!.credentialFallback = "linux-local";
  window.desktop!.updates = {
    state: async () => ({ phase: "current" }),
    command: async () => { throw new Error("Opening the warning must not issue an update command"); },
    onState: () => () => {}, onDrain: () => () => {},
  };
  await render(<App />);
  await act(async () => { const inbox = [...container.querySelectorAll<HTMLButtonElement>(".sidebar button")].find((button) => button.textContent?.trim().startsWith("Inbox")); inbox?.click(); });
  assert.equal(container.querySelectorAll(".credential-fallback-notice").length, 1);
  assert.equal(container.querySelectorAll(".update-notice").length, 1);
  assert.ok(container.querySelector(".app-update-control .update-notice-trigger"));
  assert.equal(container.querySelector(".credential-fallback-notice.update-notice"), null);
  assert.ok(container.querySelector('.list-pane .credential-fallback-notice[role="alert"]'));
  await act(async () => element<HTMLButtonElement>(container, '.credential-fallback-notice button').click());
  assert.equal(sessionStorage.getItem(FALLBACK_DISMISS_KEY), "1");
  assert.ok(container.querySelector('.credential-fallback-notice[role="status"] button[aria-expanded="false"]'));

  await act(async () => element<HTMLButtonElement>(container, '[aria-label="Settings"]').click());
  assert.equal(container.querySelectorAll(".credential-fallback-notice").length, 1);
  assert.ok(container.querySelector('.settings-pane .credential-fallback-notice.collapsed'));
  const about = [...container.querySelectorAll<HTMLButtonElement>(".settings-navigation button")]
    .find((button) => button.textContent?.trim() === "About and storage");
  assert.ok(about);
  await act(async () => about.click());
  assert.match(element(container, ".settings").textContent!, /protected by a local key and file permissions only/);
  assert.match(element(container, ".settings").textContent!, /IMAP watches for changes/);
  await act(async () => element<HTMLButtonElement>(container, '.credential-fallback-notice button').click());
  assert.equal(sessionStorage.getItem(FALLBACK_DISMISS_KEY), null);
  assert.ok(container.querySelector('.settings-pane .credential-fallback-notice[role="alert"]'));

  await act(async () => element<HTMLButtonElement>(container, '.credential-fallback-notice button').click());
  await act(async () => element<HTMLButtonElement>(container, '[aria-label="Close settings"]').click());
  assert.ok(container.querySelector('.list-pane .credential-fallback-notice.collapsed'));
  await render(null);
  await render(<App />);
  await act(async () => { const inbox = [...container.querySelectorAll<HTMLButtonElement>(".sidebar button")].find((button) => button.textContent?.trim().startsWith("Inbox")); inbox?.click(); });
  assert.ok(container.querySelector('.list-pane .credential-fallback-notice.collapsed'));
  await render(null);
  sessionStorage.clear();
  await render(<App />);
  await act(async () => { const inbox = [...container.querySelectorAll<HTMLButtonElement>(".sidebar button")].find((button) => button.textContent?.trim().startsWith("Inbox")); inbox?.click(); });
  assert.ok(container.querySelector('.list-pane .credential-fallback-notice[role="alert"]'));
  assert.ok(api.calls.every((call) => ["GET /api/bootstrap", "GET /api/state", "GET /api/workspace", "GET /api/outbox"].includes(call)), "No account or provider mutation");
}));

test("unconfigured Microsoft sign-in is not offered and shows Entra setup instructions", () => {
  const html = settings(false);
  assert.doesNotMatch(html, /<button class="action">Continue with Microsoft/);
  assert.doesNotMatch(chooser(false), /<button class="action">Continue with Microsoft/);
  assert.match(html, /Microsoft Entra/);
  assert.match(html, /\/api\/oauth\/microsoft\/callback/);
});

test("the chooser offers configured Microsoft sign-in through the authenticated start route", () => {
  const providerHtml = chooser(false, { microsoftConfigured: true });
  assert.match(providerHtml, /<button class="action">Continue with Microsoft/);
  assert.ok(!providerHtml.includes('href="/api/oauth/microsoft'), "Microsoft sign-in starts through the authenticated start route");
});

test("a failed Microsoft account offers reconnect on desktop and guidance on paired phones", () => {
  const html = renderToStaticMarkup(
    <SettingsPage
      state={{
        ...state,
        microsoftConfigured: true,
        microsoftClientId: "ms-client-id",
        accounts: [{ id: "ms-1", email: "user@contoso.test", provider: "microsoft", error: "Token revoked" }],
      }}
      busy={false}
      api={async <T,>() => ({} as T)}
      perform={async () => {}}
      onConnectAccount={() => {}}
      onNotice={() => {}}
      windowSide="left"
      onWindowSide={() => {}}
      interaction={defaults}
      onInteraction={() => {}}
      section="accounts"
      appearance={defaultAppearance}
      scheme="dark"
      onAppearance={() => true}
    />,
  );
  assert.match(html, /Reconnect with Microsoft/);
  assert.ok(!html.includes('href="/api/oauth/microsoft'), "Microsoft sign-in starts through the authenticated start route");

  const transientHtml = renderToStaticMarkup(
    <SettingsPage
      state={{
        ...state,
        microsoftConfigured: true,
        microsoftClientId: "ms-client-id",
        accounts: [{
          id: "ms-2",
          email: "outlook-transient@example.test",
          provider: "microsoft",
          error: "Too many requests",
          syncFailure: { kind: "transient", phase: "list", code: "RATE_LIMIT", status: 429 },
        }],
      }}
      busy={false}
      api={async <T,>() => ({} as T)}
      perform={async () => {}}
      onConnectAccount={() => {}}
      onNotice={() => {}}
      windowSide="left"
      onWindowSide={() => {}}
      interaction={defaults}
      onInteraction={() => {}}
      section="accounts"
      appearance={defaultAppearance}
      scheme="dark"
      onAppearance={() => true}
    />,
  );
  assert.match(transientHtml, /Retry connection/);
  assert.ok(!transientHtml.includes("Reconnect with Microsoft"));

  const phoneAccountsHtml = renderToStaticMarkup(
    <SettingsPage
      state={{
        ...state,
        googleSignInOnDesktopOnly: true,
        microsoftConfigured: true,
        microsoftClientId: "ms-client-id",
        accounts: [{
          id: "ms-3",
          email: "outlook-phone@example.test",
          provider: "microsoft",
          error: "Auth failed",
          syncFailure: { kind: "auth", phase: "auth", code: "invalid_grant", status: 400 },
        }],
      }}
      busy={false}
      api={async <T,>() => ({} as T)}
      perform={async () => {}}
      onConnectAccount={() => {}}
      onNotice={() => {}}
      windowSide="left"
      onWindowSide={() => {}}
      interaction={defaults}
      onInteraction={() => {}}
      section="accounts"
      appearance={defaultAppearance}
      scheme="dark"
      onAppearance={() => true}
    />,
  );
  assert.match(phoneAccountsHtml, /Reconnect with Microsoft on the desktop\./);
  assert.ok(!phoneAccountsHtml.includes("Continue with Microsoft"));
  assert.doesNotMatch(phoneAccountsHtml, /<button[^>]*>Reconnect with Microsoft<\/button>/);
  assert.doesNotMatch(phoneAccountsHtml, /<button[^>]*>Retry connection<\/button>/);

  const phoneConnectionHtml = renderToStaticMarkup(
    <SettingsPage
      state={{ ...state, googleSignInOnDesktopOnly: true, microsoftConfigured: false }}
      busy={false}
      api={async <T,>() => ({} as T)}
      perform={async () => {}}
      onConnectAccount={() => {}}
      onNotice={() => {}}
      windowSide="left"
      onWindowSide={() => {}}
      interaction={defaults}
      onInteraction={() => {}}
      section="connection"
      appearance={defaultAppearance}
      scheme="dark"
      onAppearance={() => true}
    />,
  );
  assert.ok(!phoneConnectionHtml.includes("Open Microsoft Entra"));
  assert.ok(!phoneConnectionHtml.includes("Save Microsoft settings"));
});
