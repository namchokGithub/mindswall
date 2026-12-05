import assert from "node:assert/strict";
import test from "node:test";
import { formatDuration } from "../src/formatDuration.ts";

test("durations show hours and minutes", () => {
  assert.equal(formatDuration(0), "0m");
  assert.equal(formatDuration(59), "0m");
  assert.equal(formatDuration(5 * 60 + 30), "5m");
  assert.equal(formatDuration(128 * 3600 + 42 * 60), "128h 42m");
  assert.equal(formatDuration(3600), "1h 0m");
  assert.equal(formatDuration(-10), "0m");
});
