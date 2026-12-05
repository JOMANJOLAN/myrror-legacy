import assert from "node:assert/strict";
import { parseCommandError } from "../src/lib/api/error-protocol.ts";
assert.deepEqual(parseCommandError({ code: "busy" }), { code: "busy" });
assert.deepEqual(parseCommandError({ code: "internal" }), { code: "internal" });
for (const value of ["old message", new Error("old message"), { code: "busy", message: "legacy" }, { code: "missing" }, {}, null]) {
  assert.throws(() => parseCommandError(value), TypeError);
}
console.log("Strict desktop error protocol passed");
