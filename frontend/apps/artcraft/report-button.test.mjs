// node --test frontend/apps/artcraft/report-button.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");

test("the main window shows the feedback step after the setup card", () => {
  const report = read("app/src/report/report.ts");
  assert.match(report, /PublikReport\.step\(\{[\s\S]*wants_first_run/);
  assert.match(read("app/src/report/publik-report.js"), /Found a bug\? Have an idea\?/);
});

test("the bug button stands directly after Settings, and is on the sign-in page", () => {
  const bar = read("app/src/components/signaled/TopBar/TopBar.tsx");
  assert.match(bar, /aria-label="Settings"[\s\S]{0,700}<\/Tooltip>\s*(\{\/\*[^}]*\*\/\}\s*)?<BugButton/);
  const gate = read("../../../crates/desktop/artcraft/src/services/publik/gate/publik_gate_window.rs");
  assert.match(gate, /aria-label="Report a Bug"/);
  assert.match(read("app/src/report/publik-report.js"), /APP_SLUG = "artcraft"/);
});
