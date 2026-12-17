import { existsSync } from "node:fs";

// Run the optimized release binary if it exists, otherwise fall back to a dev `cargo run`.
// Extra args are forwarded: `bun run run -- --map maps/maps.txt --no-monsters`
const releaseBin = existsSync("target/release/rustman.exe")
  ? "target/release/rustman.exe"
  : "target/release/rustman";

const args = process.argv.slice(2);
const cmd = existsSync(releaseBin)
  ? [releaseBin, ...args]
  : ["cargo", "run", "--", ...args];

const proc = Bun.spawn(cmd, {
  stdin: "inherit",
  stdout: "inherit",
  stderr: "inherit",
});
process.exit(await proc.exited);
