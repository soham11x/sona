#!/usr/bin/env node
import { createInterface } from "node:readline";
import { once } from "node:events";
import { createSona } from "./index.js";

const engine = await createSona();
for await (const line of createInterface({ input: process.stdin, crlfDelay: Infinity })) {
  const reply = engine.request(line);
  if (reply && !process.stdout.write(reply + "\n")) await once(process.stdout, "drain");
}
