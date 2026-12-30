const assert = require("node:assert/strict");
const { test } = require("node:test");
const { indexes } = require("./via-registries.cjs");

test("expands sequential and sparse registry index encodings", () => {
  assert.deepEqual(indexes({ id: 0, size: 3, val: [8, 12, 5] }), [4, 10, 7]);
  assert.deepEqual(indexes({ id: 1, size: 7, val: [2, 8, 2, 12] }), [0, 1, 4, 5, 6, 10, 11]);
  assert.deepEqual(indexes({ id: 2, size: 3, val: [1, 4] }), [0, 2, 2]);
  assert.deepEqual(indexes({ id: 2, size: 3, val: [1, 4], nofill: 1 }), [-1, 2, -1]);
  assert.deepEqual(indexes({ id: 3, size: 3 }), [0, 1, 2]);
  assert.throws(() => indexes({ id: 1, size: 3, val: [0, 128] }), /Truncated/);
});
