import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { parse } from "vue/compiler-sfc";

async function actionRows(component) {
  const source = await readFile(new URL(`../src/components/${component}.vue`, import.meta.url), "utf8");
  const { descriptor } = parse(source);
  const rows = [];
  function visit(node) {
    if (node.props?.some(prop => prop.name === "class" && prop.value?.content === "exit-actions")) {
      rows.push(node.children.filter(child => child.tag === "button"));
    }
    for (const child of node.children ?? []) visit(child);
  }
  visit(descriptor.template.ast);
  return rows;
}

const label = button => button.children.map(child => child.content).join("");
const focused = button => button.props.some(prop => prop.name === "autofocus");
const primary = button => button.props.some(prop => prop.name === "class" && prop.value?.content === "modal-primary");

test("deleting a game keeps cancel on the right as the safe default", async () => {
  const [[remove, cancel]] = await actionRows("SaveLibrary");
  assert.deepEqual([remove, cancel].map(label), ["移入回收站", "取消"]);
  assert.equal(focused(remove), false);
  assert.equal(primary(remove), false);
  assert.equal(focused(cancel), true);
  assert.equal(primary(cancel), true);
});

test("leaving the application keeps the safe default on the right", async () => {
  const [[exit, stay]] = await actionRows("ExitDialog");
  assert.deepEqual([exit, stay].map(label), ["退出弈知", "再留一会"]);
  assert.equal(focused(exit), false);
  assert.equal(focused(stay), true);
  assert.equal(primary(stay), true);
});

test("saving and continuing put the primary action first and cancel last", async () => {
  const rows = await actionRows("GameFiles");
  assert.deepEqual(rows.map(row => row.map(label)), [
    ["保存", "不保存", "取消"], ["保存", "取消"], ["开始续弈", "取消"],
  ]);
  assert.ok(rows.every(row => primary(row[0])));
  assert.equal(focused(rows[0][0]), true);
  assert.equal(focused(rows[2][0]), true);
});
