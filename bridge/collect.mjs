import { readFile, writeFile, mkdir, mkdtemp } from "node:fs/promises";
import { isAbsolute, join } from "node:path";
import { createHash, randomUUID } from "node:crypto";
import { pathToFileURL } from "node:url";

const chunks = [];
for await (const c of process.stdin) chunks.push(c);
const { id, worker, model, source, kind, candidate } = JSON.parse(
  Buffer.concat(chunks).toString("utf8"),
);
const file = {
  tests: "tests.txt",
  annotate: "annotated.txt",
  fixtures: "fixtures.json",
}[kind];
if (!file || !Number.isSafeInteger(id) || !candidate.trim())
  throw Error("invalid task");
if (kind === "fixtures") {
  const rows = JSON.parse(candidate);
  if (!Array.isArray(rows) || !rows.length || rows.length > 10)
    throw Error("invalid fixture data");
}
const hash = (s) => createHash("sha256").update(s).digest("hex");
const root = join(process.env.LOCALAPPDATA, "AI-Hub", "deliveries");
await mkdir(root, { recursive: true });
const taskId = "hub-" + id;
const dir = await mkdtemp(join(root, taskId + "-"));
const workspace = join(dir, "workspace", "candidate");
await mkdir(workspace, { recursive: true });
const save = async (name, data) => {
  const target = join(dir, name);
  await writeFile(target, data, { flag: "wx" });
  return target;
};
const contract = {
  worker,
  model,
  kind,
  sourceSha256: hash(source),
  sha256: hash(candidate),
  file,
};
await save("contract.json", JSON.stringify(contract));
const dispatch = process.env.AI_HUB_AGENTDISPATCH;
const common = {
  ...contract,
  taskId,
  path: join(workspace, file),
  review: "pending",
  tested: false,
};
if (!dispatch) {
  // The portable collector never interprets candidate text as a program.
  const archive = await save("candidate.txt", candidate);
  await writeFile(common.path, candidate, { flag: "wx" });
  for (const path of [archive, common.path]) {
    if (hash(await readFile(path)) !== contract.sha256)
      throw Error("digest mismatch");
  }
  const proof = { ...common, attemptId: randomUUID(), collector: "embedded" };
  await save("delivery.json", JSON.stringify(proof));
  console.log(JSON.stringify(proof));
} else {
  if (!isAbsolute(dispatch))
    throw Error("AgentDispatch requires an absolute module directory");
  const { scanTree } = await import(pathToFileURL(join(dispatch, "files.mjs")));
  const { runTask, inspect } = await import(
    pathToFileURL(join(dispatch, "runner.mjs"))
  );
  // The trusted writer receives only the proposed text. It cannot run the model's code.
  const writer = await save("writer.mjs", await readFile("writer.mjs"));
  const config = {
    schemaVersion: 1,
    stateRoot: join(dir, "state"),
    workspaceRoots: [join(dir, "workspace")],
    allowExternal: false,
    providers: {},
    executors: {
      collect: {
        kind: "process-jsonl",
        command: "$node",
        args: [writer],
        approved: true,
        external: false,
        trustedFiles: [writer],
      },
    },
  };
  const task = {
    schemaVersion: 1,
    taskId,
    revision: 1,
    executorRef: "collect",
    providerRef: null,
    instructionsFile: "contract.json",
    inputFiles: ["candidate.txt"],
    candidateWorkspace: workspace,
    baseline: { kind: "manifest", digest: (await scanTree(workspace)).digest },
    requiredCapabilities: { progress: true },
    limits: {
      wallTimeMs: 15000,
      maxOutputBytes: 65536,
      maxArtifactBytes: 524288,
      maxConcurrent: 1,
      maxAttempts: 1,
    },
    externalCalls: { allowed: false },
    review: { required: true, autoMerge: false },
    allowUnconfinedExecutor: true,
    expectedArtifacts: [file],
    deliveryFile: "delivery.json",
  };
  await save("candidate.txt", candidate);
  const configFile = await save("config.json", JSON.stringify(config));
  const taskFile = await save("task.json", JSON.stringify(task));
  const state = await runTask(taskFile, configFile);
  if (state.execution !== "succeeded")
    throw Error("collection failed: " + state.execution);
  const proof = await inspect(configFile, taskId);
  if (
    !proof.currentOutputMatches ||
    !proof.artifactCopiesMatch ||
    !proof.result.files.some(
      (f) => f.path === file && f.sha256 === contract.sha256,
    )
  )
    throw Error("digest mismatch");
  console.log(
    JSON.stringify({
      ...common,
      collector: "AgentDispatch",
      attemptId: state.attemptId,
    }),
  );
}
