// Capture on the development GPU. Only explicitly selected synthetic data
// crosses the machine boundary. Never package logs or tracked input.
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";

const root = resolve(import.meta.dir, "..");
const repository = "diegoag64/overslop";
const publish = process.argv.includes("--publish");
const pr = `https://github.com/${repository}/pull/1`;
if (process.argv.slice(2).some(a => a !== "--publish"))
  throw Error("Unknown option; fix: use bun vr/evidence.mjs [--publish]");
function run(cmd, env = process.env, cwd = root) {
  const result = Bun.spawnSync(cmd, { cwd, env, stderr: "inherit", stdout: "pipe", maxBuffer: 16 << 20 });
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
  if (publish && (git("branch", "--show-current") !== "overslop-vr" ||
      git("rev-parse", "fork/overslop-vr") !== commit))
    throw Error("Unexpected branch; fix: push the tested overslop-vr commit to the fork first");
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
const metrics = lines.filter(s => /^(district -?\d|[\w-]+ (feedback:|mean RGB difference:)|[\w-]+: \d+ (marker|electric|drone|changed) pixels|Pool pixels|Fence edge|\d+ changed pixels)/.test(s));
// Use only files emitted by this invocation, even if an older inspection
// left extra PNGs in target/debug.
const images = lines.map(s => basename(s)).filter(s => /^[a-z0-9-]+-[01]\.png$/.test(s));
const spectator = lines.map(s => basename(s)).filter(s => /^spectator-[a-z-]+\.png$/.test(s));
const resize = lines.find(s => s.startsWith("Spectator half-size mean linear error "));
if (!resize) throw Error("Missing preview check; fix: inspect the half-size spectator frame");
if (spectator.length !== 13)
  throw Error("Incomplete spectator gallery; fix: inspect all thirteen desktop camera poses");
for (const name of spectator) copyFileSync(join(target, "debug", name), join(out, name));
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
if (timings.length < 8 || !["map", "crosswind"].every(name => timings.some(s => s.startsWith(name + " ")))) throw Error("Incomplete benchmark; fix: check bun vr/run.mjs bench high");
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
  commit, captured: new Date().toISOString(), preset:"high", poses, spectator, resize, result, tests, metrics, timings, desktop,
  build: "Windows PCVR build and OpenXR loader staging passed",
  scope: "Synthetic poses, Windows Vulkan, 64 mm eye separation. Validation enabled during inspection. Timings exclude readback, validation, OpenXR, encoding and streaming. No live headset measurements.",
};
put("report.json", JSON.stringify(report, null, 2)+"\n");

const reports = [];
function add(name, body, attachments = []) {
  const file = name.replaceAll(" ", "-").toLowerCase() + ".md";
  put(file, `# ${name}\n\nHigh · Windows Vulkan · ${commit.slice(0, 8)} · ${report.captured}\n\n${body}\n`);
  reports.push({ name, file, attachments });
}
const table = timings.map(line => {
  const [, scene, median, p95] = line.match(/^(\w+) .*median ([\d.]+) ms, p95 ([\d.]+) ms$/);
  return `| ${scene} | ${median} | ${p95} |`;
});
const details = (label, values) => `<details><summary>${label}</summary>\n\n~~~text\n${values.join("\n")}\n~~~\n\n</details>`;
add("PCVR verification", [
  report.build + ". The inspection captured " + poses.length + " stereo pairs.",
  // Cargo can append a reason to each ignored test. Use its totals directly.
  "**" + result.match(/\d+ (?:passed|failed|ignored)/g).join(" · ") + "**",
  report.scope,
  "## Offscreen stereo performance",
  "2048 × 2048 per eye. Each scene uses 30 warmup pairs and 120 measured pairs.",
  ["| Scene | Median (ms) | p95 (ms) |", "| --- | ---: | ---: |", ...table].join("\n"),
  details("Test results", tests),
  details("Rendering, traversal and controller checks", metrics),
  "## Desktop comparison",
  ...desktop.map(s => `### ${s.name} · tick ${s.ticks}\n\n![Desktop ${s.name}](./desktop-${s.name}.png)\n\n${details("Image metrics", [s.hash, JSON.stringify(s.metrics, null, 2)])}`),
].join("\n\n"), desktop.map(s => "desktop-" + s.name + ".png"));

add("PCVR spectator", [
  "The dedicated 2560 × 1440 desktop camera uses the same scene and tracked equipment as the headset.",
  "The resize check compares the center of a 1280 × 720 frame with the average of each corresponding 2 × 2 block in the full-size firing view. " + resize + " (limit 0.003).",
  ...spectator.map(name => `![${name.slice(10,-4)}](./${name})`)
].join("\n\n"), spectator);

const groups = [
  ["Weapon wheel and physical reloads", "gear-wheel gear-locked gear-eject gear-carry gear-seat", "The wheel highlights Solar Flare in Free Roam and shows it locked in a new run. The Arc Comet ejects a spent cell, the support hand carries a spare and the receiver cycles after insertion."],
  ["Aiming and range", "aim-settings aim-yellowjacket aim-comet aim-solar aim-prism aim-sidewinder aim-wildfire aim-breacher aim-left aim-laser aim-hit", "The right eye looks through each optic. The left-handed Comet uses the left eye. The final pair of poses shows a laser and a recorded hit on the 5 m plate."],
  ["Comfort", "comfort comfort-clear comfort-motion comfort-left", "The Comfort tab, the same forward movement with the vignette off and strong, then the left-hand weapon and right-hand launcher. Compare the unmasked spectator recording view."],
  ["Tactical sprint and defenses", "defense-ready defense-recovery defense-tactical defense-guard", "The wrist shows Mend and Failsafe before and after a hit. A double tap on Sprint activates the gold TAC indicator and advances Pacemaker. A dodge adds temporary guard to stored shield."],
  ["Physical melee", "punch-ready punch-impact punch-follow melee-fang", "A tracked left jab lands once during a Yellowjacket reload. The target loses 42 HP and the gun keeps reloading. A separate right-hand sweep with Fang hits once without a trigger press."],
  ["Crosswind Practice", "crosswind-menu crosswind-countdown crosswind-teams crosswind-duel crosswind-scores crosswind-ffa crosswind-finish", "Choose a mode, enter the harbor, fire a tracked shot at a staged courier and check standings. A separate local Free for All runs to completion with seven bots."],
  ["Solo progression", "solo-title solo-roam solo-ready solo-arsenal solo-dpad solo-owned solo-results solo-retry", "Highlight Free Roam with the D-pad, then start solo with the pointer. Select Arc Comet with the D-pad, buy with A and retry at another crossroad after a simulated defeat."],
  ["OVERSLOP", "combo-links combo-active combo-wave", "The wrist meter fills on a slide and running jump. A dodge activates four seconds of OVERSLOP. The next KO sends an electric wave across the ground."],
  ["Basin map", "map-open map-aim map-pin map-route", "Raise the left wrist, aim at a destination, set a waypoint and follow the gold marker in the basin."],
  ["Pause menu", "pause pause-aim pause-guide pause-restart cancel resume", "Pause the run, point at Controls, check the bindings, cancel a restart and an options edit, then resume."],
  ["Build", "shop-mods shop-arsenal shop-aim shop-powers shop-hover shop-sale", "The right controller selects a tab and buys Fire Bomb while the run stays paused."],
  ["Powers", "cast-gravity cast-fire cast-storm", "Gravity Bomb, Fire Bomb and Storm Grenade after impact."],
  ["Later rounds", "round-5 round-20 round-21 round-30 round-warning", "The two Basin titans, the full 24-enemy roster and the Hollow Court."],
  ["Controls and equipment", "controls graphics graphics-lean preview radar", "Compare the bindings page, the fixed settings panel before and after an 18 cm lean, the graphics preview and the launcher radar."],
  ["Grappling", "hook-gloves hook-idle hook-aim hook-cast hook-swing hook-release", "Compare gloves and equipment at the same pose, then follow the sight, attachment, swing and release."],
  ["Basin and water", "basin lean offset pool pool-shift animated", "Check the fence disparity, world-locked surfaces, pool stability during a 1 mm shift and waterfall motion."],
  ["District travel", "district-west district-east district-court district-return", "The same scene visits the west, east and closed Court gates before returning to spawn."],
  ["Cable car", "district-car district-moving", "The eastern hopper travels along its sloping cable over 1.25 seconds with both cameras fixed."],
  ["Weapons and reloads", "sidewinder comet yellowjacket solar void wildfire fang breacher reload", "Compare all eight weapons and the Breacher reload."],
  ["Firing and impacts", "fire arrival range contact debris", "Follow the muzzle flash, drone arrival, Arc Comet chain hit and lingering debris."],
  ["Combat and tracking", "lost ready wave flight attack far clear down", "Check tracking recovery, incoming fire, distant enemies and both replay prompts."],
];
const remaining = new Set(poses);
for (const [topic, labels, caption] of [...groups, ["Additional captures", "", "Additional inspection poses."]]) {
  const selected = labels ? labels.split(" ").filter(p => remaining.delete(p)) : [...remaining];
  if (!selected.length) continue;
  const rows = selected.map(p => {
    const title = p.replaceAll("-", " ");
    return `### ${title}\n\n| Left eye | Right eye |\n| --- | --- |\n| ![${title} left](./${p}-0.png) | ![${title} right](./${p}-1.png) |`;
  });
  add("PCVR " + topic, [caption, "Synthetic views with 64 mm eye separation.", ...rows].join("\n\n"),
      selected.flatMap(p => [p+"-0.png", p+"-1.png"]));
}

console.log(result, poses.length, "pairs", reports.length, "reports", out);
if (publish) {
  checkSource();
  if (git("ls-remote", "fork", "refs/heads/overslop-vr").split(/\s/)[0] !== commit)
    throw Error("Remote changed; fix: capture the current PR head");
  for (const { name, file, attachments } of reports) {
    console.log("Publishing", name);
    console.log(run(["gh", "pr-artifact", "publish", pr, "--commit", commit,
      "--name", name, "--body-file", file, ...attachments.flatMap(image => ["--attach", "./"+image])],
      process.env, out));
  }
}
