import assert from "node:assert/strict";
import test from "node:test";
import { formatCountdown, formatDuration } from "../src/formatDuration.ts";

test("durations show hours and minutes", () => {
  assert.equal(formatDuration(0), "0m");
  assert.equal(formatDuration(59), "0m");
  assert.equal(formatDuration(5 * 60 + 30), "5m");
  assert.equal(formatDuration(128 * 3600 + 42 * 60), "128h 42m");
  assert.equal(formatDuration(3600), "1h 0m");
  assert.equal(formatDuration(-10), "0m");
});

test("countdowns show minutes and seconds, or hours and minutes", () => {
  assert.equal(formatCountdown(755), "12m 35s");
  assert.equal(formatCountdown(5), "0m 05s");
  assert.equal(formatCountdown(3900), "1h 05m");
  assert.equal(formatCountdown(-1), "0m 00s");
});
