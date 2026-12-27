import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { createRenderer, h, nextTick, ref } from "vue";
import { compileScript, parse } from "vue/compiler-sfc";
import ts from "typescript";
import { selectPiece } from "../src/chess/board.ts";

// Compile the actual board and observe its rendered selection between pointer events.
const filename = new URL("../src/components/ChessBoard.vue", import.meta.url);
const { descriptor } = parse(await readFile(filename, "utf8"));
const script = compileScript(descriptor, { id: "board-test", inlineTemplate: true }).content;
const compiled = ts.transpileModule(script, {
  compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext },
}).outputText.replace(/from ["']([^"']+)["']/g, (_, path) => {
  const url = path === "vue" ? import.meta.resolve("vue") : new URL(path + ".ts", filename).href;
  return `from ${JSON.stringify(url)}`;
});
const { default: ChessBoard } = await import("data:text/javascript;base64," + Buffer.from(compiled).toString("base64"));

function node() {
  return {
    props: {}, children: [], parent: null,
    getScreenCTM: () => ({ inverse: () => ({}) }),
    setPointerCapture() {}, hasPointerCapture: () => false, releasePointerCapture() {},
  };
}
function remove(child) {
  if (child.parent) child.parent.children.splice(child.parent.children.indexOf(child), 1);
  child.parent = null;
}
function insert(child, parent, anchor) {
  remove(child);
  child.parent = parent;
  const index = anchor ? parent.children.indexOf(anchor) : parent.children.length;
  parent.children.splice(index, 0, child);
}

test("a click keeps the horse lifted across pointer release and selects it only once", async t => {
  const original = globalThis.DOMPoint;
  globalThis.DOMPoint = class {
    constructor(x, y) { this.x = x; this.y = y; }
    matrixTransform() { return this; }
  };
  t.after(() => { globalThis.DOMPoint = original; });
  const renderer = createRenderer({
    createElement: node, createText: node, createComment: node,
    setText() {}, setElementText() {},
    parentNode: child => child.parent,
    nextSibling: child => child.parent?.children[child.parent.children.indexOf(child) + 1] ?? null,
    patchProp(child, key, _, value) { child.props[key] = value; },
    insert, remove,
    insertStaticContent(_, parent, anchor) {
      const child = node();
      insert(child, parent, anchor);
      return [child, child];
    },
  });
  const selected = ref(null);
  const legalMoves = ["h0g2", "h0i2"];
  let clicks = 0;
  const drops = [];
  const root = node();
  const app = renderer.createApp({ setup() {
    return () => h(ChessBoard, {
      side: "red", selected: selected.value, legalMoves, interactive: true,
      fen: "rnbakabnr/9/1c2c4/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RNBAKABNR w - - 0 2",
      onPieceDrop: movement => drops.push(movement),
      onSquareClick(square) {
        clicks++;
        selected.value = selectPiece(square, selected.value, legalMoves).selected;
      },
    });
  } });
  app.mount(root);
  t.after(() => app.unmount());
  const board = root.children[0];
  const horse = board.children.find(child => child.props["data-row"] === 9 && child.props["data-column"] === 7);
  const lifted = () => horse.props.class.includes("lifted");
  const event = { button: 0, isPrimary: true, pointerId: 1, clientX: 438, clientY: 553 };
  assert.equal(lifted(), false);
  await board.props.onPointerdown(event);
  await nextTick();
  assert.equal(lifted(), true);
  board.props.onPointerup(event);
  await nextTick();
  assert.equal(lifted(), true);
  await board.props.onClick(event);
  await nextTick();
  assert.equal(lifted(), true);
  assert.equal(selected.value, "h0");
  assert.equal(clicks, 1);

  await board.props.onPointerdown(event);
  await nextTick();
  board.props.onPointerup(event);
  await nextTick();
  await board.props.onClick(event);
  await nextTick();
  assert.equal(lifted(), false);
  assert.equal(selected.value, null);
  assert.equal(clicks, 2);

  await board.props.onPointerdown(event);
  await nextTick();
  const destination = { ...event, clientX: 382, clientY: 443 };
  board.props.onPointermove(destination);
  board.props.onPointerup(destination);
  await nextTick();
  await board.props.onClick(destination);
  assert.deepEqual(drops, ["h0g2"]);
  assert.equal(clicks, 2);
  assert.equal(lifted(), false);
});
