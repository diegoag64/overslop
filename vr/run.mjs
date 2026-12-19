import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

const mode = process.argv[2];
if (!["inspect", "bench", "build", "pcvr"].includes(mode))
  throw Error("Unknown mode; fix: run bun vr/run.mjs inspect, bench, build or pcvr");
function run(cmd, capture = false) {
  const result = Bun.spawnSync(cmd, {
    cwd: import.meta.dir,
    env: { ...process.env },
    stdout: capture ? "pipe" : "inherit",
    stderr: "inherit",
  });
  if (result.exitCode !== 0) process.exit(result.exitCode ?? 1);
  return result.stdout;
}

const manifest = Bun.TOML.parse(await Bun.file(join(import.meta.dir, "../Cargo.toml")).text());
const pin = manifest.package.metadata["exact-game"].engine;
const git = (...args) => run(["git", "-C", "../engine", ...args], true).toString().trim();
if (git("rev-parse", "HEAD") !== pin || git("status", "--porcelain"))
  throw Error(`Unexpected engine checkout; fix: point engine at a clean checkout of ${pin}`);

const meta = JSON.parse(run(["cargo", "metadata", "--locked", "--format-version=1"], true));
const shader = join(meta.target_directory, "basin.vk");
run(["cargo", "run", "--locked", "-p", "basin-bake", "--", shader]);
process.env.BASIN_SHADER = shader;
process.env.EXACT_VULKAN_MANIFEST_SHA256 = new Bun.CryptoHasher("sha256")
  .update(await Bun.file(shader).arrayBuffer()).digest("hex");
if (mode === "inspect") run(["cargo", "test", "--locked", "--", "--show-output"]);
run(["cargo", "build", "--locked"]);
const exe = join(meta.target_directory, "debug", "overslop-vr.exe");
if (mode === "build" || mode === "pcvr") {
  const sdk = meta.packages.find(p => p.name === "exact-game-quest-vulkan");
  const tools = join(dirname(sdk.manifest_path), "../../tools/pcvr.mjs");
  const { stagePcVr } = await import(pathToFileURL(tools).href);
  await stagePcVr(exe);
}
if (mode !== "build") run([exe, "--" + mode, ...process.argv.slice(3)]);
