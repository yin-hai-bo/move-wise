import assert from "node:assert/strict";
import test from "node:test";
import { renderAiMarkdown } from "../src/chess/aiMarkdown.ts";

test("renders headings, emphasis, lists and tables", () => {
  const result = renderAiMarkdown("## 局面\n\n**优势**、*注意*\n\n- 炮二平五\n- 马8进7\n\n| 走法 | 评分 |\n|---|---|\n| 炮二平五 | +0.35 |");
  assert.match(result, /<h2>局面<\/h2>/);
  assert.match(result, /<strong>优势<\/strong>/);
  assert.match(result, /<em>注意<\/em>/);
  assert.match(result, /<ul>/);
  assert.match(result, /<table>/);
});

test("untrusted AI response cannot insert HTML, external images or clickable links", () => {
  const result = renderAiMarkdown('<script>alert(1)</script>\n\n![test](https://example.com/img.png)\n\n[链接](https://example.com)\n\n<https://example.com>');
  assert.match(result, /&lt;script&gt;/);
  assert.doesNotMatch(result, /<(?:script|img|a)\b/i);
});
