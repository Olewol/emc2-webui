import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { nightlyVersionPattern, releaseTags, releaseVersion } from "./release-version.mjs";

export function ciVersion(version, env, tags = [], sourceTags = []) {
  assert.match(version, /^\d+\.\d+\.\d+$/, "Commit a release version before building");
  const ref = env.EMC2_BUILD_REF || env.GITHUB_REF;
  if (env.EMC2_NIGHTLY_VERSION) {
    assert.match(ref ?? "", /^[0-9a-f]{40}$/, "Nightly release requires a commit SHA");
    assert.match(env.EMC2_NIGHTLY_VERSION, nightlyVersionPattern, "Invalid nightly release version");
    assert.match(env.GITHUB_RUN_NUMBER ?? "", /^[1-9]\d*$/, "GITHUB_RUN_NUMBER must be a positive integer");
    assert.ok(env.EMC2_NIGHTLY_VERSION.endsWith(`.${env.GITHUB_RUN_NUMBER}`), "Nightly version must match this run");
    return env.EMC2_NIGHTLY_VERSION;
  }
  if (env.EMC2_RELEASE_VERSION) {
    assert.match(ref ?? "", /^[0-9a-f]{40}$/, "Automatic release requires a commit SHA");
    assert.match(env.EMC2_RELEASE_VERSION, /^\d+\.\d+\.\d+$/, "Invalid automatic release version");
    assert.equal(env.EMC2_RELEASE_VERSION, releaseVersion(version, tags, sourceTags), "Automatic release must reuse its source tag, use the new source major or minor version, or use the next unused patch version");
    return env.EMC2_RELEASE_VERSION;
  }
  if (ref?.startsWith("refs/tags/") || /^v\d+\.\d+\.\d+$/.test(ref ?? "")) {
    const tag = ref.startsWith("refs/tags/") ? ref.slice("refs/tags/".length) : ref;
    if (tag === `v${version}`) return version;
    if (/^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(tag) && sourceTags.includes(tag) && releaseVersion(version, tags, sourceTags) === tag.slice(1)) {
      return tag.slice(1);
    }
    assert.fail("Release tag must match package.json or the highest stable tag at HEAD");
  }
  for (const key of ["GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT"])
    assert.match(env[key] ?? "", /^[1-9]\d*$/, `${key} must be a positive integer`);
  return `${version}-ci.${env.GITHUB_RUN_ID}.${env.GITHUB_RUN_ATTEMPT}`;
}

if (import.meta.main) {
  const pkg = JSON.parse(readFileSync("package.json", "utf8"));
  const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
  assert.equal(lock.version, pkg.version);
  assert.equal(lock.packages[""].version, pkg.version);
  if (process.env.EMC2_RELEASE_VERSION || process.env.EMC2_NIGHTLY_VERSION) {
    const head = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
    assert.equal(process.env.EMC2_BUILD_REF || process.env.GITHUB_REF, head, "Automatic release source must match HEAD");
  }
  const ref = process.env.EMC2_BUILD_REF || process.env.GITHUB_REF;
  const tag = ref?.startsWith("refs/tags/") ? ref.slice("refs/tags/".length) : ref;
  const needsTags = !process.env.EMC2_NIGHTLY_VERSION && (
    Boolean(process.env.EMC2_RELEASE_VERSION) ||
    (/^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(tag ?? "") && tag !== `v${pkg.version}`)
  );
  const { tags, sourceTags } = needsTags ? releaseTags() : { tags: [], sourceTags: [] };
  const version = ciVersion(pkg.version, process.env, tags, sourceTags);
  for (const key of ["GITHUB_RUN_NUMBER", "GITHUB_RUN_ATTEMPT"])
    assert.match(process.env[key] ?? "", /^[1-9]\d*$/, `${key} must be a positive integer`);
  pkg.version = lock.version = lock.packages[""].version = version;
  const buildVersion = `${process.env.GITHUB_RUN_NUMBER}.${process.env.GITHUB_RUN_ATTEMPT}`;
  if (pkg.build) {
    pkg.build.buildNumber = process.env.GITHUB_RUN_NUMBER;
    pkg.build.buildVersion = buildVersion;
  }
  writeFileSync("package.json", `${JSON.stringify(pkg, null, 2)}\n`);
  writeFileSync("package-lock.json", `${JSON.stringify(lock, null, 2)}\n`);
  console.log(`Build version: ${version} (${buildVersion})`);
}
