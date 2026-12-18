// Capture on the development GPU. Only explicitly selected synthetic data
// crosses the machine boundary. Never package logs or tracked input.
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const repository = "diegoag64/overslop";
const stage = process.argv.includes("--stage");
function run(cmd, env = process.env) {
  const result = Bun.spawnSync(cmd, { cwd: root, env, stderr: "inherit", stdout: "pipe", maxBuffer: 16 << 20 });
  if (result.exitCode !== 0) {
    console.error(result.stdout.toString());
    throw Error(`Command failed; fix: check the output of ${cmd.join(" ")}`);
  }
  return result.stdout.toString().trim();
}
const git = (...args) => run(["git", ...args]);
const commit = git("rev-parse", "HEAD");
function checkSource() {
  if (git("status", "--porcelain") || git("rev-parse", "HEAD") !== commit)
    throw Error("Source changed; fix: commit the intended changes before capturing evidence");
  if (stage && git("branch", "--show-current") !== "overslop-vr")
    throw Error("Unexpected branch; fix: stage only from overslop-vr");
}
checkSource();
const target = join(import.meta.dir, "target");
mkdirSync(target, { recursive: true });
const dir = mkdtempSync(join(target, "evidence-"));
const out = join(dir, "bundle");
mkdirSync(out);
const put = (name, content) => writeFileSync(join(out, name), content);
const capture = (mode, validation) => {
  console.log(`Running PCVR ${mode}`);
  const env = { ...process.env };
  if (validation) env.EXACT_VK_VALIDATE = "1";
  else delete env.EXACT_VK_VALIDATE;
  return run([process.execPath, "vr/run.mjs", mode, "high"], env).split(/\r?\n/);
};
const lines = capture("inspect", true);
const tests = lines.filter(s => /^test [\w:]+ \.\.\. (ok|ignored)/.test(s));
const result = lines.find(s => s.startsWith("test result: ok."));
if (!result || !tests.length)
  throw Error("Missing test results; fix: check the cargo test output in vr/run.mjs");
const metrics = lines.filter(s => /^(district -?\d|[\w-]+ (feedback:|mean RGB difference:)|[\w-]+: \d+ (marker|electric|drone) pixels|Pool pixels|Fence edge|\d+ changed pixels)/.test(s));
// Use only files emitted by this invocation, even if an older inspection
// left extra PNGs in target/debug.
const images = lines.map(s => basename(s)).filter(s => /^[a-z0-9-]+-[01]\.png$/.test(s));
const poses = [...new Set(images.map(name => name.slice(0,-6)))];
if (!poses.length || images.length !== poses.length * 2)
  throw Error("Missing stereo pair; fix: inspect both eye readbacks");
for (const pose of poses) {
  for (const eye of [0,1]) {
    const name = `${pose}-${eye}.png`;
    if (!images.includes(name)) throw Error(`Missing ${name}; fix: inspect both eye readbacks`);
    copyFileSync(join(target, "debug", name), join(out, name));
  }
}
capture("build", false);
const timings = capture("bench", false).filter(s => /^[\w-]+ offscreen stereo, .*median [\d.]+ ms, p95 [\d.]+ ms$/.test(s));
if (timings.length < 4) throw Error("Incomplete benchmark; fix: check bun vr/run.mjs bench high");
const desktopBun = process.env.EXACT_GAME_BUN || process.execPath;
console.log("Running desktop inspection");
run([desktopBun, "engine/game/dev/game.mjs", "--dir", root, "inspect"]);
const desktop = JSON.parse(readFileSync(join(root,"target/inspect/report.json"), "utf8")).shots
  .filter(s => ["start","settled"].includes(s.name))
  .map(({name, ticks, hash, metrics}) => {
    copyFileSync(join(root,"target/inspect",name+".png"), join(out,"desktop-"+name+".png"));
    return {name, ticks, hash, metrics};
  });
if (desktop.length !== 2) throw Error("Incomplete desktop inspection; fix: check ./game inspect");
checkSource();
const report = {
  commit, captured: new Date().toISOString(), preset:"high", poses, result, tests, metrics, timings, desktop,
  build: "Windows PCVR build and OpenXR loader staging passed",
  scope: "Synthetic poses, Windows Vulkan, 64 mm eye separation. Validation enabled during inspection. Timings exclude readback, validation, OpenXR, encoding and streaming. No live headset measurements.",
};
put("report.json", JSON.stringify(report, null, 2)+"\n");
const escape = s => s.replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;");
const gallery = (title, left, right) => `<section id="${title}"><h2>${title}</h2><div>${[left,right].map(name =>
  `<a href="${name}.png"><img loading="lazy" alt="${name}" src="${name}.png">${name}</a>`).join("")}</div></section>`;
put("index.html", `<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>OVERSLOP · PCVR evidence</title>
<style>body{background:#11192c;color:#f9f6e7;font:16px/1.55 system-ui;margin:3vw auto;width:94%;max-width:1500px}h1,h2{color:#ffc545}h2{text-transform:capitalize}div{display:grid;grid-template-columns:1fr 1fr;gap:1rem}img{display:block;width:100%}a{color:#72eadb;margin-right:.6rem}pre{white-space:pre-wrap;overflow-wrap:anywhere}summary{cursor:pointer}</style>
<h1>OVERSLOP · PCVR · High</h1><p>${commit} · ${report.captured}</p>
<p>${report.scope}</p><p>${report.build} · ${escape(result)}</p>
<pre>${escape(timings.join("\n"))}</pre>
<details><summary>Tests and rendering checks</summary><pre>${escape([...tests,...metrics].join("\n"))}</pre></details>
<h2>${poses.length} stereo pairs</h2><p>Left eye (0) and right eye (1). Select an image to open the full resolution.</p>
<nav>${poses.map(p=>`<a href="#${p}">${p}</a>`).join(" ")}</nav>
${poses.map(p=>gallery(p,p+"-0",p+"-1")).join("")}
${gallery("desktop","desktop-start","desktop-settled")}`);
put("SHA256SUMS", readdirSync(out).sort().map(name =>
  new Bun.CryptoHasher("sha256").update(readFileSync(join(out,name))).digest("hex")+"  "+name+"\n").join(""));
const zip = join(dir, "evidence.zip");
run(["tar.exe", "-a", "-cf", zip, "-C", out, ...readdirSync(out)]);
console.log(result, poses.length, "pairs", ...timings, zip);
if (stage) {
  checkSource();
  // An unpublished, SHA-specific transfer. The Actions job removes it
  // after uploading the artifact. No captures enter the source history.
  const tag = "pcvr-evidence-"+commit;
  run(["gh","release","create",tag,zip,"--repo",repository,"--draft","--target","overslop-vr",
    "--title",tag,"--notes","Temporary transfer for the PCVR evidence workflow. Do not publish."]);
  console.log("Staged",commit,"for the next push to fork/overslop-vr");
}
