import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

const root = path.resolve(import.meta.dirname, "..");

export function gpuiInstallerName(version) {
  if (typeof version !== "string" || !version.trim()) {
    throw new Error("Expected a non-empty version for the Windows GPUI installer.");
  }
  return `Emc2-${version}-win-x64.exe`;
}

export function findMakensis({
  env = process.env,
  exists = existsSync,
  readdir = readdirSync,
  probe = (cmd) => spawnSync(cmd, ["/VERSION"], { stdio: "ignore", windowsHide: true }).status === 0,
} = {}) {
  const candidates = [];
  if (env.MAKENSIS) candidates.push(env.MAKENSIS);
  candidates.push(
    "C:\\Program Files (x86)\\NSIS\\makensis.exe",
    "C:\\Program Files\\NSIS\\makensis.exe",
  );
  if (env.LOCALAPPDATA) {
    const cacheRoot = path.win32.join(env.LOCALAPPDATA, "electron-builder", "Cache", "nsis");
    if (exists(cacheRoot)) {
      const dirs = readdir(cacheRoot)
        .filter((name) => name.startsWith("nsis-"))
        .sort()
        .reverse();
      for (const dir of dirs) {
        candidates.push(
          path.win32.join(cacheRoot, dir, "Bin", "makensis.exe"),
          path.win32.join(cacheRoot, dir, "makensis.exe"),
        );
      }
    }
  }
  for (const candidate of candidates) {
    if (exists(candidate)) return candidate;
  }
  if (probe("makensis")) return "makensis";
  throw new Error("Could not find makensis.exe. Install NSIS (makensis) on Windows.");
}

export function stageGpuiBundle(stageDir, { tray, frontend, service, icon }) {
  mkdirSync(stageDir, { recursive: true });
  const files = [
    [tray, "Emc2.exe"],
    [frontend, "emc2-gpui-prototype.exe"],
    [service, "emc2-mail-service.exe"],
    [icon, "icon.ico"],
  ];
  for (const [source, destination] of files) {
    if (!existsSync(source)) {
      throw new Error(`Missing GPUI package input: ${source}`);
    }
    copyFileSync(source, path.join(stageDir, destination));
  }
  return files.map(([, destination]) => path.join(stageDir, destination));
}

export function writeWindowsManifest(outDir, {
  version,
  installerName = gpuiInstallerName(version),
  installerPath = path.join(outDir, installerName),
  releaseDate = new Date().toISOString(),
}) {
  const bytes = readFileSync(installerPath);
  if (bytes.length === 0) {
    throw new Error(`GPUI installer is empty: ${installerPath}`);
  }
  const sha512 = createHash("sha512").update(bytes).digest("base64");
  const size = bytes.length;
  const manifest = [
    `version: ${version}`,
    "files:",
    `  - url: ${installerName}`,
    `    sha512: ${sha512}`,
    `    size: ${size}`,
    `path: ${installerName}`,
    `sha512: ${sha512}`,
    `releaseDate: '${releaseDate}'`,
    "",
  ].join("\n");
  const manifestPath = path.join(outDir, "latest.yml");
  writeFileSync(manifestPath, manifest, "utf8");
  return { manifestPath, sha512, size };
}

export function nsisInstallerArgs({ version, stageDir, outFile, iconPath, installerScript }) {
  return [
    "/NOCD",
    "/INPUTCHARSET", "UTF8",
    `/DVERSION=${version}`,
    `/DSTAGE_DIR=${stageDir}`,
    `/DOUTFILE=${outFile}`,
    `/DICON_PATH=${iconPath}`,
    installerScript,
  ];
}

export function packageGpuiWindows({
  repoRoot = root,
  outDir = path.join(root, "release"),
} = {}) {
  if (process.platform !== "win32" || process.arch !== "x64") {
    throw new Error("GPUI installer packaging currently supports Windows x64 only.");
  }
  const { version } = JSON.parse(readFileSync(path.join(repoRoot, "package.json"), "utf8"));
  const target = "x86_64-pc-windows-msvc";
  const host = /^host: (.*)$/m.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))?.[1]?.trim();
  const cross = target !== host;
  const manifestPath = path.join(repoRoot, "desktop", "gpui-prototype", "Cargo.toml");
  const targetDir = path.join(repoRoot, "desktop", "gpui-prototype", "target");
  execFileSync("cargo", [
    "build", "--manifest-path", manifestPath, "--locked", "--release",
    ...(cross ? ["--target", target] : []), "--target-dir", targetDir, "-j", "4",
  ], { cwd: repoRoot, stdio: "inherit" });

  const serverManifestPath = path.join(repoRoot, "server-rs", "Cargo.toml");
  const serverTargetDir = path.join(repoRoot, "server-rs", "target");
  execFileSync("cargo", [
    "build", "--manifest-path", serverManifestPath, "--locked", "--release",
    ...(cross ? ["--target", target] : []), "--target-dir", serverTargetDir, "-j", "4",
  ], { cwd: repoRoot, stdio: "inherit" });

  const releaseBinDir = path.join(targetDir, ...(cross ? [target] : []), "release");
  const serverReleaseBinDir = path.join(serverTargetDir, ...(cross ? [target] : []), "release");
  const serviceBinary = path.join(serverReleaseBinDir, "emc2-mail-service.exe");
  const iconPath = path.join(repoRoot, "build", "icon.ico");
  const installerScript = path.join(repoRoot, "desktop", "gpui-prototype", "installer.nsi");
  mkdirSync(outDir, { recursive: true });
  const installerName = gpuiInstallerName(version);
  const outFile = path.join(outDir, installerName);
  const makensis = findMakensis();

  const stageDir = mkdtempSync(path.join(tmpdir(), "emc2-gpui-stage-"));
  try {
    stageGpuiBundle(stageDir, {
      tray: path.join(releaseBinDir, "emc2-preview-tray.exe"),
      frontend: path.join(releaseBinDir, "emc2-gpui-prototype.exe"),
      service: serviceBinary,
      icon: iconPath,
    });
    execFileSync(makensis, nsisInstallerArgs({ version, stageDir, outFile, iconPath, installerScript }),
      { cwd: repoRoot, stdio: "inherit" });
  } finally {
    rmSync(stageDir, { recursive: true, force: true, maxRetries: 3 });
  }

  if (!existsSync(outFile) || statSync(outFile).size === 0) {
    throw new Error(`GPUI installer was not produced: ${outFile}`);
  }
  writeWindowsManifest(outDir, { version, installerName, installerPath: outFile });
  console.log(`PASS: packaged ${installerName} and latest.yml`);
  return outFile;
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  try {
    packageGpuiWindows();
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
