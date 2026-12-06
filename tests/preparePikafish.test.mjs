import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const hash = data => createHash("sha256").update(data).digest("hex");
const windowsTest = process.platform === "win32" ? test : test.skip;

async function fixture(t) {
  const root = await mkdtemp(path.join(tmpdir(), "movewise-prepare-test-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const resources = path.join(root, "src-tauri/resources/pikafish");
  await Promise.all(["scripts", "third_party/pikafish", "src-tauri/resources/pikafish"].map(
    dir => mkdir(path.join(root, dir), { recursive: true }),
  ));
  await copyFile(new URL("../scripts/prepare-pikafish.ps1", import.meta.url), path.join(root, "scripts/prepare-pikafish.ps1"));
  const assets = { "pikafish.exe": "test executable", "Pikafish-source.zip": "test source archive", "pikafish.nnue": "test network" };
  const responses = { ...assets };
  const requests = [];
  const server = createServer((req, res) => {
    requests.push(req.url);
    const body = responses[req.url.slice(1)];
    res.writeHead(body === undefined ? 404 : 200);
    res.end(body ?? "Not found");
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  t.after(() => new Promise(resolve => server.close(resolve)));
  await writeFile(path.join(root, "third_party/pikafish/engine.json"), JSON.stringify({
    releaseUrl: `http://127.0.0.1:${server.address().port}`,
    binarySha256: hash(assets["pikafish.exe"]),
    sourceSha256: hash(assets["Pikafish-source.zip"]),
    networkUrl: `http://127.0.0.1:${server.address().port}/pikafish.nnue`,
    networkSha256: hash(assets["pikafish.nnue"]),
  }), "utf8");
  return {
    assets, responses, requests,
    read: name => readFile(path.join(resources, name), "utf8"),
    write: (name, data) => writeFile(path.join(resources, name), data, "utf8"),
    run: (...args) => new Promise((resolve, reject) => {
      const child = spawn("powershell", ["-NoProfile", "-File", "scripts/prepare-pikafish.ps1", ...args], { cwd: root, windowsHide: true });
      let output = "";
      child.stdout.on("data", data => { output += data; });
      child.stderr.on("data", data => { output += data; });
      child.on("error", reject);
      child.on("close", code => resolve({ code, output }));
    }),
    files: () => readdir(resources),
  };
}

windowsTest("engine prepare downloads verified assets and reuses them offline", async t => {
  const f = await fixture(t);
  const first = await f.run();
  assert.equal(first.code, 0, first.output);
  for (const [name, content] of Object.entries(f.assets)) assert.equal(await f.read(name), content);
  assert.equal(f.requests.length, 3);
  const second = await f.run();
  assert.equal(second.code, 0, second.output);
  assert.equal(f.requests.length, 3, "matching resources must not access the network");
});

windowsTest("engine prepare repairs only the mismatched resource", async t => {
  const f = await fixture(t);
  await f.write("pikafish.exe", f.assets["pikafish.exe"]);
  await f.write("pikafish.nnue", f.assets["pikafish.nnue"]);
  await f.write("Pikafish-source.zip", "corrupt source");
  const result = await f.run();
  assert.equal(result.code, 0, result.output);
  assert.deepEqual(f.requests, ["/Pikafish-source.zip"]);
  assert.equal(await f.read("Pikafish-source.zip"), f.assets["Pikafish-source.zip"]);
});

for (const failure of ["checksum", "404"]) {
  windowsTest(`engine prepare preserves existing files on ${failure} failure`, async t => {
    const f = await fixture(t);
    await f.write("pikafish.exe", "old executable");
    await f.write("Pikafish-source.zip", "old source");
    if (failure === "checksum") f.responses["Pikafish-source.zip"] = "unexpected archive";
    else delete f.responses["Pikafish-source.zip"];
    const result = await f.run();
    assert.notEqual(result.code, 0, result.output);
    if (failure === "checksum") assert.match(result.output, /SHA-256 mismatch/);
    else assert.match(result.output, /404/);
    assert.deepEqual(f.requests, ["/pikafish.exe", "/Pikafish-source.zip"]);
    assert.equal(await f.read("pikafish.exe"), "old executable");
    assert.equal(await f.read("Pikafish-source.zip"), "old source");
    assert.deepEqual((await f.files()).sort(), ["Pikafish-source.zip", "pikafish.exe"]);
  });
}

windowsTest("network checksum failure does not install any staged assets", async t => {
  const f = await fixture(t);
  f.responses["pikafish.nnue"] = "unexpected network";
  const result = await f.run();
  assert.notEqual(result.code, 0, result.output);
  assert.match(result.output, /SHA-256 mismatch for pikafish.nnue/);
  assert.equal(f.requests.length, 3);
  assert.deepEqual(await f.files(), []);
});

windowsTest("explicit local repository mode does not fall back to downloads", async t => {
  const f = await fixture(t);
  const result = await f.run("-EngineRepository", "missing-repository");
  assert.notEqual(result.code, 0, result.output);
  assert.match(result.output, /Pikafish repository not found/);
  assert.equal(f.requests.length, 0);
});
