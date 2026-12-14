export type UpdateReason = "development" | "mac-signing" | "platform" | "appimage" |
  "metadata" | "candidate" | "network" | "download" | "verification" | "mail-busy" |
  "cancelled" | "installer" | "installer-target";

export type UpdateChannel = "stable" | "nightly";

export type UpdateState = {
  phase: "idle" | "checking" | "current" | "available" | "downloading" |
    "ready" | "installing" | "unsupported" | "unavailable" | "error";
  method?: "mac-installer";
  version?: string;
  percent?: number;
  reason?: UpdateReason;
  channel?: UpdateChannel;
};

export type UpdateCommand = "check" | "download" | "install";

export interface UpdateBridge {
  state: () => Promise<UpdateState>;
  command: (command: UpdateCommand) => Promise<UpdateState>;
  setChannel?: (channel: UpdateChannel) => Promise<UpdateState>;
  onState: (callback: (state: UpdateState) => void) => () => void;
  onDrain: (callback: () => Promise<void>) => () => void;
}

export function versionParts(version: string, stable: boolean) {
  const match = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z.-]+))?(?:\+([0-9A-Za-z.-]+))?$/.exec(version);
  if (!match || version.length > 100 || (stable && (match[4] || match[5]))) return null;
  const parts = match.slice(1, 4).map(Number);
  if (parts.some((part) => !Number.isSafeInteger(part))) return null;
  if (match[4]?.split(".").some((part) => !part || (/^\d+$/.test(part) && part.length > 1 && part.startsWith("0")))) return null;
  if (match[5]?.split(".").some((part) => !part)) return null;
  return { parts, prerelease: !!match[4] };
}
export function isHigherStableVersion(candidate: string, current: string) {
  const next = versionParts(candidate, true), installed = versionParts(current, false);
  if (!next || !installed) return false;
  for (let i = 0; i < 3; i++) {
    if (next.parts[i] !== installed.parts[i]) return next.parts[i] > installed.parts[i];
  }
  return installed.prerelease;
}

export function nightlyVersionParts(version: string) {
  const parsed = versionParts(version, false);
  const match = /^\d+\.\d+\.\d+-nightly\.([1-9]\d{7})\.([1-9]\d*)$/.exec(version);
  if (!parsed || !match) return null;
  const run = Number(match[2]);
  return Number.isSafeInteger(run) ? [...parsed.parts, Number(match[1]), run] : null;
}

export function isHigherNightlyVersion(candidate: string, current: string) {
  const next = nightlyVersionParts(candidate), installed = versionParts(current, false);
  if (!next || !installed) return false;
  for (let i = 0; i < 3; i++) {
    if (next[i] !== installed.parts[i]) return next[i] > installed.parts[i];
  }
  const nightly = nightlyVersionParts(current);
  return !!nightly && (next[3] > nightly[3] || next[3] === nightly[3] && next[4] > nightly[4]);
}

export function updateReleaseVersion(tag: unknown, prerelease: unknown, channel: UpdateChannel) {
  if (typeof tag !== "string" || !tag.startsWith("v")) return;
  const version = tag.slice(1);
  if (channel === "nightly" ? prerelease === true && nightlyVersionParts(version) :
      prerelease === false && versionParts(version, true)) return version;
}
