#!/usr/bin/env node
// Waits until VERSION of every package NAME can be fetched from REGISTRY
// as npm install fetches it, since npm accepts a publish before it serves
// it: the abbreviated metadata npm install requests lists VERSION, and the
// tarball it names answers a HEAD request. Fails if that takes longer than
// TIMEOUT seconds. Copies of the metadata cached before then may still
// lack the version, so it then waits for the longest max-age the registry
// declared for it.
//
//   node npm/wait.js REGISTRY VERSION TIMEOUT NAME...
"use strict";

const { setTimeout: sleep } = require("node:timers/promises");

// The Accept header npm install sends, from pacote's lib/registry.js.
const abbreviated =
  "application/vnd.npm.install-v1+json; q=1.0, application/json; q=0.8, */*";
const interval = 10_000;

// The metadata's max-age in seconds once VERSION can be fetched, else null.
// Each request ends after the interval or at the deadline.
async function available(registry, name, version, deadline) {
  const signal = () =>
    AbortSignal.any([deadline, AbortSignal.timeout(interval)]);
  const metadata = await fetch(new URL(name, registry), {
    headers: { accept: abbreviated },
    signal: signal(),
  });
  if (!metadata.ok) {
    return null;
  }
  const maxAge = /max-age=(\d+)/.exec(metadata.headers.get("cache-control"));
  const tarball = (await metadata.json()).versions?.[version]?.dist?.tarball;
  if (!tarball) {
    return null;
  }
  const download = await fetch(tarball, { method: "HEAD", signal: signal() });
  return download.ok ? Number(maxAge?.[1] ?? 0) : null;
}

async function main() {
  const [registry, version, timeout, ...names] = process.argv.slice(2);
  if (!registry || !version || !(Number(timeout) > 0) || !names.length) {
    console.error("usage: node npm/wait.js REGISTRY VERSION TIMEOUT NAME...");
    process.exit(2);
  }
  const base = registry.endsWith("/") ? registry : `${registry}/`;
  const deadline = AbortSignal.timeout(Number(timeout) * 1000);
  const waiting = new Set(names);
  let maxAge = 0;
  try {
    while (waiting.size) {
      for (const name of waiting) {
        const age = await available(base, name, version, deadline).catch(
          () => null,
        );
        deadline.throwIfAborted();
        if (age !== null) {
          console.log(`${name}@${version} can be fetched`);
          waiting.delete(name);
          maxAge = Math.max(maxAge, age);
        }
      }
      if (waiting.size) {
        await sleep(interval, undefined, { signal: deadline });
      }
    }
  } catch (error) {
    if (!deadline.aborted) {
      throw error;
    }
    const missing = [...waiting].map((name) => `${name}@${version}`);
    console.error(
      `cannot be fetched from ${base} within ${timeout} s: ${missing.join(", ")}`,
    );
    process.exit(1);
  }
  if (maxAge) {
    console.log(`waiting ${maxAge} s for cached metadata to expire`);
    await sleep(maxAge * 1000);
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
