// Local MCP smoke test. No prompts, job submissions, credentials or controller changes.
import { spawnSync } from "node:child_process";
import { strict as assert } from "node:assert";
import { fileURLToPath } from "node:url";

const exe = fileURLToPath(new URL("../AI-Hub.exe", import.meta.url));
const request = (id, method, params = {}) => ({ jsonrpc: "2.0", id, method, params });
const status = (id, args) => request(id, "tools/call", { name: "hub_status", arguments: args });
const messages = [
  request(1, "initialize", {
    protocolVersion: "2025-06-18",
    capabilities: {},
    clientInfo: { name: "status-size-test", version: "1" },
  }),
  { jsonrpc: "2.0", method: "notifications/initialized" },
  request(2, "tools/list"),
  status(3, {}),
  status(4, { compact: true }),
];
const result = spawnSync(exe, ["--client", "codex", "mcp"], {
  input: messages.map(m => JSON.stringify(m)).join("\n") + "\n",
  encoding: "utf8", windowsHide: true, timeout: 25000,
});
assert.equal(result.status, 0, "Start the local AI Hub service before measuring");
const [init, tools, full, compact] = result.stdout.trim().split(/\r?\n/).map(line => JSON.parse(line).result);
assert.equal(init.serverInfo.name, "ai-hub");
assert.equal(tools.tools.length, 9);
assert.ok(tools.tools.find(t => t.name === "hub_status").inputSchema.properties.compact);
assert.ok(tools.tools.find(t => t.name === "hub_models").inputSchema.properties.worker.enum.includes("antigravity"));
const payload = response => {
  assert.equal(response.isError, false);
  return response.content[0].text;
};
const a = payload(full), b = payload(compact);
const base = JSON.parse(a), slim = JSON.parse(b);
for (const key of ["version", "client", "clientModel", "canDelegate", "today", "updated"]) {
  assert.equal(base[key], slim[key], "State changed during the measurement");
}
for (const key of ["controller", "controllerModel", "version", "mcp", "preferred", "codexTrial", "antigravityAuto"]) {
  assert.equal(base.config[key], slim.config[key], "Policy changed during the measurement");
}
assert.equal(base.config.models.antigravity, slim.config.models.antigravity);
const fullBytes = Buffer.byteLength(a);
const compactBytes = Buffer.byteLength(b);
assert.ok(compactBytes < fullBytes);
console.log({ version: slim.version, fullBytes, compactBytes,
  reductionPercent: Number((100 * (1 - compactBytes / fullBytes)).toFixed(1)),
  controller: slim.config.controller, codexCanDelegate: slim.canDelegate });
