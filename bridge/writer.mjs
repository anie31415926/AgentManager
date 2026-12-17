import { writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
const chunks = [];
for await (const c of process.stdin) chunks.push(c);
const { taskId, revision, attemptId, inputDigest, instructions, context } =
  JSON.parse(Buffer.concat(chunks).toString("utf8"));
const { file, sha256 } = JSON.parse(instructions);
const text = context[0].content;
if (
  !["tests.txt", "annotated.txt", "fixtures.json"].includes(file) ||
  createHash("sha256").update(text).digest("hex") !== sha256
)
  throw Error("invalid candidate");
console.log(JSON.stringify({ type: "status", status: "running" }));
await writeFile(file, text, { flag: "wx" });
await writeFile(
  "delivery.json",
  JSON.stringify({
    schemaVersion: 1,
    taskId,
    revision,
    attemptId,
    inputDigest,
    status: "delivered",
    changedFiles: [{ path: file, action: "added", sha256 }],
    tests: [{ status: "not_run", reason: "review only" }],
    unimplemented: [],
    risks: ["No candidate is executed or applied."],
  }),
  { flag: "wx" },
);
console.log(JSON.stringify({ type: "final" }));
