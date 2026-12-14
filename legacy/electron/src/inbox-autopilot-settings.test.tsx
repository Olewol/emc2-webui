import assert from "node:assert/strict";
import { test } from "node:test";
import { act } from "react";
import { JSDOM } from "jsdom";
import { createRoot } from "react-dom/client";
import { inboxAutopilotDefaults, type InboxAutopilotSettings as Settings } from "../shared/inbox-autopilot";
import { InboxAutopilotSettings } from "./settings/InboxAutopilotSettings";

test("inbox autopilot settings save the switch and selected categories", async () => {
  const dom = new JSDOM("<!doctype html><div id='root'></div>", { url: "http://localhost/" });
  const globals = { window: dom.window, document: dom.window.document, navigator: dom.window.navigator, HTMLElement: dom.window.HTMLElement, IS_REACT_ACT_ENVIRONMENT: true };
  const old = new Map(Object.keys(globals).map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  for (const [key, value] of Object.entries(globals)) Object.defineProperty(globalThis, key, { configurable: true, value });
  const container = document.getElementById("root")!;
  const root = createRoot(container);
  let value: Settings = { ...inboxAutopilotDefaults };
  const saves: Settings[] = [];
  const render = async () => act(async () => root.render(<InboxAutopilotSettings value={value} busy={false} onSave={(next) => { saves.push(next); value = next; }} />));
  try {
    await render();
    const master = container.querySelector<HTMLInputElement>('input[role="switch"]')!;
    await act(async () => master.click());
    assert.deepEqual(saves.at(-1), { enabled: true, tabs: ["newsletters", "promotions"] });
    await render();
    const social = [...container.querySelectorAll<HTMLLabelElement>("label.settings-row")].find((label) => label.textContent?.includes("Social"))!.querySelector("input")!;
    await act(async () => social.click());
    assert.deepEqual(saves.at(-1), { enabled: true, tabs: ["newsletters", "promotions", "social"] });
    value = { enabled: true, tabs: ["updates"] };
    await render();
    const updates = [...container.querySelectorAll<HTMLLabelElement>("label.settings-row")].find((label) => label.textContent?.includes("Updates"))!.querySelector("input")!;
    assert.equal(updates.disabled, true, "the last enabled category cannot be removed while autopilot is on");
    assert.match(container.textContent!, /stays in the provider Inbox/);
  } finally {
    await act(async () => root.unmount());
    dom.window.close();
    for (const [key, descriptor] of old) { if (descriptor) Object.defineProperty(globalThis, key, descriptor); else Reflect.deleteProperty(globalThis, key); }
  }
});
