import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { join } from "node:path";

const metadata = JSON.parse(execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], { encoding: "utf8" }));
copyFileSync(join(metadata.target_directory, "wasm32-unknown-unknown", "release", "sona_wasm.wasm"), new URL("./sona.wasm", import.meta.url));
