const assert = require("node:assert/strict");
const { isDeepStrictEqual } = require("node:util");
const { matching } = require("./registry-rules.cjs");

function layout(block) {
  const properties = new Map();
  let stride = 1;
  for (const property of block.states.toReversed()) {
    const values = property.type === "bool" ? ["true", "false"] : property.values;
    assert.equal(values?.length, property.num_values,
      `Incomplete property values for ${block.name}.${property.name}`);
    properties.set(property.name, { values, stride });
    stride *= values.length;
  }
  assert.equal(stride, block.maxStateId - block.minStateId + 1,
    `Invalid state range for ${block.name}`);
  return properties;
}

function digit(offset, { values, stride }) {
  return Math.floor(offset / stride) % values.length;
}

function pairs(source, target) {
  const count = source.maxStateId - source.minStateId + 1;
  if (isDeepStrictEqual(source.states, target.states)) {
    assert.equal(count, target.maxStateId - target.minStateId + 1);
    return Array.from({ length: count }, (_, offset) =>
      [source.minStateId + offset, target.minStateId + offset]);
  }

  const previous = layout(source);
  const next = layout(target);
  const defaultOffset = target.defaultState - target.minStateId;
  const properties = Array.from(next, ([name, property]) => ({
    previous: previous.get(name),
    values: new Map(property.values.map((value, index) => [value, index])),
    stride: property.stride,
    defaultIndex: digit(defaultOffset, property),
  }));
  return Array.from({ length: count }, (_, offset) => {
    let mapped = target.minStateId;
    for (const property of properties) {
      const origin = property.previous;
      const value = origin ? origin.values[digit(offset, origin)] : undefined;
      mapped += (property.values.get(value) ?? property.defaultIndex) * property.stride;
    }
    return [source.minStateId + offset, mapped];
  });
}

function blockStates(source, target, key) {
  return matching(source.blocksArray, target.blocksArray, key)
    .flatMap(([from, to]) => pairs(from, to));
}

module.exports = { blockStates, digit, layout };
