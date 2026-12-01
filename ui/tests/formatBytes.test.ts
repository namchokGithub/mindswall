import { test } from "node:test";
import assert from "node:assert/strict";
import { formatBytes } from "../src/formatBytes.ts";

test("byte counts read like file sizes", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(1023), "1023 B");
  assert.equal(formatBytes(1536), "1.5 KB");
  assert.equal(formatBytes(12 * 1024 * 1024), "12 MB");
  assert.equal(formatBytes(1.44 * 1024 ** 3), "1.4 GB");
});
