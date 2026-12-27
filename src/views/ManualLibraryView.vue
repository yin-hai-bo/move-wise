<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowRef, watch } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import ChessBoard from "../components/ChessBoard.vue";
import { playMoveSound } from "../audio/feedback";
import { chooseVariation, mainLine, manualMoveSound, parseManual, type ManualGame, type ManualNode } from "../chess/manual";
import { readManualLibrary, readXqfFiles, saveManualBook, selectManualLibraryDirectory, type ImportFailure, type ImportFile, type ManualBook } from "../chess/manualLibrary";
import games from "../data/meihuapu.json";

defineEmits<{ back: [] }>();
const books = shallowRef<ManualBook[]>([]);
const directory = ref("");
const desktop = isTauri();
const bookName = ref<string | null>(null);
const loadingBooks = ref(true);
const activeBook = computed(() => books.value.find(book => book.name === bookName.value) ?? { name: "梅花谱", games });
const chapters = computed(() => [...new Set(activeBook.value.games.map(game => game.chapter))].map(name => ({
  name, games: activeBook.value.games.filter(game => game.chapter === name),
})));
const game = shallowRef<ManualGame>();
const line = shallowRef<ManualNode[]>([]);
const primary = shallowRef<ManualNode[]>([]);
const step = ref(0);
const error = ref("");
const page = ref<HTMLElement>();
const moves = ref<HTMLElement>();
const current = computed(() => line.value[step.value]);
const fork = computed(() => line.value.findIndex((node, i) => node !== primary.value[i]));
const nextMove = computed(() => line.value[step.value + 1]);
const importDialog = ref<HTMLDialogElement>();
const filePicker = ref<HTMLInputElement>();
const folderPicker = ref<HTMLInputElement>();
const importName = ref("");
const selectedFiles = shallowRef<ImportFile[]>([]);
const picking = ref(false);
const importing = ref(false);
const completed = ref(0);
const importError = ref("");
const report = shallowRef<{ added: number; duplicates: number; failures: ImportFailure[] }>();

async function refreshLibrary(reset?: boolean) {
  loadingBooks.value = true;
  error.value = "";
  try {
    const library = reset === undefined ? await readManualLibrary() : await selectManualLibraryDirectory(reset);
    books.value = library.books;
    directory.value = library.directory;
    if (!books.value.some(book => book.name === bookName.value)) bookName.value = null;
  } catch (cause) { error.value = `无法读取本地棋书库：${String(cause)}`; }
  finally { loadingBooks.value = false; }
}

onMounted(() => refreshLibrary());

function selectBook(name: string | null) {
  bookName.value = name;
  game.value = undefined;
  error.value = "";
}

function showImport() {
  importName.value = bookName.value ?? "";
  selectedFiles.value = [];
  importError.value = "";
  report.value = undefined;
  importDialog.value?.showModal();
}

function pickFiles(event: Event) {
  const input = event.target as HTMLInputElement;
  const files = Array.from(input.files ?? []);
  input.value = "";
  if (!files.length) return;
  applyFiles(files, files[0].webkitRelativePath?.split("/")[0]);
}

function applyFiles(files: ImportFile[], folder?: string | null) {
  selectedFiles.value = files.filter(file => /\.xqf$/i.test(file.name));
  report.value = undefined;
  importError.value = selectedFiles.value.length ? "" : "没有找到 XQF 棋谱文件。";
  if (folder && !importName.value.trim()) importName.value = folder;
}

interface NativeSelection {
  folderName: string | null;
  files: { name: string; relativePath: string; data: { Ok: number[] } | { Err: string } }[];
}

async function chooseFiles(folder: boolean) {
  if (!isTauri()) {
    (folder ? folderPicker : filePicker).value?.click();
    return;
  }
  if (picking.value || importing.value) return;
  picking.value = true;
  try {
    const selected = await invoke<NativeSelection | null>("pick_xqf_files", { folder });
    if (!selected) return;
    applyFiles(selected.files.map(file => ({
      name: file.name,
      webkitRelativePath: folder ? `${selected.folderName ?? "."}/${file.relativePath}` : "",
      async arrayBuffer() {
        if ("Err" in file.data) throw new Error(file.data.Err);
        return Uint8Array.from(file.data.Ok).buffer;
      },
    })), selected.folderName);
  } catch (cause) {
    importError.value = `无法选择棋谱：${String(cause)}`;
  } finally { picking.value = false; }
}

async function importBook() {
  const name = importName.value.trim();
  if (!name || !selectedFiles.value.length || importing.value) return;
  importing.value = true;
  completed.value = 0;
  importError.value = "";
  report.value = undefined;
  try {
    const result = await readXqfFiles(selectedFiles.value, count => { completed.value = count; });
    if (result.games.length) {
      const saved = await saveManualBook(name, result.games, directory.value);
      books.value = [...books.value.filter(book => book.name !== name), saved.book].sort((a, b) => a.name.localeCompare(b.name, "zh-CN"));
      selectBook(name);
      report.value = { added: saved.added, duplicates: saved.duplicates, failures: result.failures };
    } else {
      report.value = { added: 0, duplicates: 0, failures: result.failures };
    }
    selectedFiles.value = [];
  } catch {
    importError.value = "无法保存导入的棋书，请重试。";
  } finally {
    importing.value = false;
    if (report.value) {
      await nextTick();
      importDialog.value?.querySelector<HTMLButtonElement>('button[type="submit"]')?.focus();
    }
  }
}

function resultLabel(result: string) {
  return result === "1-0" ? "主线红胜" : result === "0-1" ? "主线黑胜" : result === "1/2-1/2" ? "主线和棋" : "结果未注明";
}

function open(record: ManualGame) {
  error.value = "";
  try {
    primary.value = mainLine(parseManual(record));
    line.value = primary.value;
    step.value = 0;
    game.value = record;
  } catch {
    error.value = "无法读取此局棋谱。";
  }
}

function jump(index: number) {
  step.value = Math.max(0, Math.min(index, line.value.length - 1));
}

function choose(node: ManualNode) {
  if (node !== nextMove.value) line.value = chooseVariation(line.value, step.value, node);
  jump(step.value + 1);
}

function returnToMainLine() {
  const index = fork.value;
  line.value = primary.value;
  jump(index < 0 ? step.value : Math.min(step.value, index - 1));
}

watch(current, (node, previous) => {
  const sound = manualMoveSound(previous, node);
  if (sound) playMoveSound(sound);
});

watch([step, line], async () => {
  await nextTick();
  moves.value?.querySelector('[aria-current="step"]')?.scrollIntoView({ block: "nearest" });
  if (game.value && !page.value?.contains(document.activeElement)) page.value?.focus({ preventScroll: true });
});
</script>

<template>
  <main ref="page" class="manuals" tabindex="-1" @keydown.left.prevent="game && jump(step - 1)" @keydown.right.prevent="game && jump(step + 1)">
    <header>
      <div>
        <small>{{ bookName === null ? '名谱研习 · 清代 王再越' : '名谱研习 · 个人棋书' }}</small>
        <h1>《{{ activeBook.name }}》</h1>
      </div>
      <button @click="game ? game = undefined : $emit('back')">{{ game ? '返回目录' : '返回首页' }}</button>
    </header>
    <p v-if="error" role="alert">{{ error }}</p>
    <template v-if="!game">
      <div class="book-bar">
        <nav class="books" aria-label="棋书库">
          <button :aria-pressed="bookName === null" :disabled="loadingBooks" @click="selectBook(null)">梅花谱 · 内置</button>
          <button v-for="book in books" :key="book.name" :aria-pressed="bookName === book.name" :disabled="loadingBooks" @click="selectBook(book.name)">{{ book.name }}</button>
        </nav>
        <button class="import-button" :disabled="loadingBooks || (desktop && !directory)" @click="showImport">＋ 导入 XQF 棋书</button>
      </div>
      <p v-if="loadingBooks" role="status">正在读取个人棋书…</p>
      <p class="description">{{ chapters.length }} 章 · {{ activeBook.games.length }} 局</p>
      <div class="catalog" :aria-label="`${activeBook.name}目录`">
        <section v-for="chapter in chapters" :key="chapter.name" class="chapter">
          <h2>{{ chapter.name }} <small>{{ chapter.games.length }} 局</small></h2>
          <button v-for="(record, index) in chapter.games" :key="index" class="record" :disabled="loadingBooks" @click="open(record)">
            <span>{{ record.title }}</span><span aria-hidden="true">›</span>
          </button>
        </section>
      </div>
      <small class="source">{{ bookName === null ? '棋谱来源：engineXQ 古谱库（公共领域历史着法）。本版暂未收录人工评注。' : '个人导入的 XQF 棋书 · 保存在本地' }}</small>
      <details v-if="desktop" class="library-settings">
        <summary>棋书库存储目录</summary>
        <p class="library-path">{{ directory || '尚未读取目录' }}</p>
        <div class="file-buttons">
          <button :disabled="loadingBooks" @click="refreshLibrary(false)">更改目录</button>
          <button :disabled="loadingBooks" @click="refreshLibrary(true)">恢复默认</button>
        </div>
        <p>备份或迁移时复制目录内的 movewise-books.json 文件。更改目录后读取所选目录中的棋书。</p>
      </details>
    </template>
    <section v-else-if="current" class="session">
      <div class="board-panel">
        <ChessBoard side="red" :fen="current.fen" :last-move="current.movement || undefined"
          :selected="null" :legal-moves="[]" :interactive="false" />
        <div class="controls" aria-label="棋谱回放">
          <button :disabled="step === 0" @click="jump(0)">起始</button>
          <button :disabled="step === 0" @click="jump(step - 1)">← 上一步</button>
          <span aria-live="polite">{{ step }} / {{ line.length - 1 }} 步</span>
          <button :disabled="!nextMove" @click="jump(step + 1)">下一步 →</button>
          <button :disabled="!nextMove" @click="jump(line.length - 1)">末着</button>
        </div>
      </div>
      <aside class="detail">
        <div class="heading">
          <small>{{ game.chapter }} · {{ resultLabel(game.result) }}</small>
          <h2>{{ game.title }}</h2>
          <small v-if="game.red || game.black">{{ game.red || '未注明' }} 对 {{ game.black || '未注明' }}</small>
          <small v-if="game.sourceFile" class="file-source">{{ game.sourceFile }}</small>
        </div>
        <section class="annotation" aria-label="当前着法评注">
          <h3>{{ current.notation }} · 评注</h3>
          <p>{{ current.comment || '暂无人工评注。' }}</p>
        </section>
        <section class="variations" aria-label="后续着法">
          <div class="section-heading">
            <h3>{{ current.children.length > 1 ? '选择变着' : '后续着法' }}</h3>
            <button v-if="fork >= 0" @click="returnToMainLine">返回主线</button>
          </div>
          <div v-if="current.children.length" class="choices-list">
            <button v-for="(child, index) in current.children" :key="index" :aria-pressed="nextMove === child" @click="choose(child)">
              <span>{{ child.notation }}</span><small>{{ index === 0 ? '主着' : `变着 ${index}` }}</small>
            </button>
          </div>
          <p v-else>此变化已结束。</p>
        </section>
        <div class="section-heading"><h3>着法记录</h3><small>{{ fork < 0 ? '主线' : '变着' }}</small></div>
        <div ref="moves" class="move-list" aria-label="着法记录">
          <button v-for="(node, index) in line" :key="index" :aria-current="index === step ? 'step' : undefined" @click="jump(index)">
            <small>{{ index || '—' }}</small><span>{{ node.notation }}</span><small v-if="node.children.length > 1">{{ node.children.length - 1 }} 变</small>
          </button>
        </div>
      </aside>
    </section>
    <dialog ref="importDialog" class="modal import-dialog" @cancel="(importing || picking) && $event.preventDefault()">
      <form @submit.prevent="report ? importDialog?.close() : importBook()">
        <h2>导入 XQF 棋书</h2>
        <p>选择同一本棋书的 XQF 文件或整本棋书文件夹。子文件夹将作为章节。</p>
        <label for="book-name">棋书名称</label>
        <input id="book-name" v-model="importName" class="save-input" :disabled="importing || picking" placeholder="例如：马炮争雄" autofocus />
        <div class="file-buttons">
          <button type="button" :disabled="importing || picking" @click="chooseFiles(false)">选择多个文件</button>
          <button type="button" :disabled="importing || picking" @click="chooseFiles(true)">选择棋书文件夹</button>
        </div>
        <input ref="filePicker" type="file" accept=".xqf" multiple hidden @change="pickFiles" />
        <input ref="folderPicker" type="file" webkitdirectory multiple hidden @change="pickFiles" />
        <p v-if="importing" role="status">正在导入 {{ completed }} / {{ selectedFiles.length }} 局…</p>
        <p v-else-if="selectedFiles.length">已选择 {{ selectedFiles.length }} 个 XQF 文件。</p>
        <p v-if="importError" role="alert">{{ importError }}</p>
        <template v-if="report">
          <p role="status">新增 {{ report.added }} 局，重复 {{ report.duplicates }} 局，失败 {{ report.failures.length }} 局。</p>
          <ul v-if="report.failures.length" class="failures">
            <li v-for="(failure, index) in report.failures" :key="index">{{ failure.file }}：{{ failure.reason }}</li>
          </ul>
        </template>
        <div class="file-buttons">
          <button v-if="report" type="submit" class="import-button" :disabled="importing || picking">完成</button>
          <template v-else>
            <button type="submit" class="import-button" :disabled="importing || picking || !importName.trim() || !selectedFiles.length">导入棋书</button>
            <button type="button" :disabled="importing || picking" @click="importDialog?.close()">取消</button>
          </template>
        </div>
      </form>
    </dialog>
  </main>
</template>

<style scoped>
.manuals { height: var(--page-height); max-width: 1120px; margin: auto; padding: 22px 4% 24px; display: flex; flex-direction: column; gap: 16px; }
header, .section-heading, .controls { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
.book-bar, .books, .file-buttons { display: flex; align-items: center; gap: 8px; }
.books { min-width: 0; flex: 1; overflow-x: auto; scrollbar-width: thin; padding: 3px 0; }
.books button, .import-button { flex-shrink: 0; }
.import-button { color: #ecd2a0; border-color: #cbb27c; background: #cbb27c20; }
.import-dialog { display: none; }
.import-dialog[open] { display: block; }
.import-dialog form { display: flex; flex-direction: column; gap: 14px; }
.import-dialog label { font-size: 13px; color: #dfc99d; }
.import-dialog h2 { margin: 0; }
.file-buttons { flex-wrap: wrap; }
.file-buttons:last-child { justify-content: flex-end; }
.failures { max-height: 160px; overflow: auto; margin: 0; padding-left: 18px; color: #e8aa92; font-size: 12px; overflow-wrap: anywhere; }
.file-source { display: block; overflow-wrap: anywhere; }
.library-settings { color: #a5b4a1; font-size: 12px; }
.library-settings summary { cursor: pointer; }
.library-settings p { margin-top: 8px; }
.library-settings .file-buttons { margin-top: 8px; }
.library-path { overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; }
h1, h2, h3, p { margin: 0; }
h1 { font: 28px/1.5 "STSong", "SimSun", serif; color: #e8d3ac; }
h2 { font-size: 17px; line-height: 1.6; font-weight: 500; color: #e8d3ac; }
h3 { font-size: 13px; font-weight: 500; color: #dfc99d; }
small, p { color: #a5b4a1; font-size: 12px; line-height: 1.6; }
[role="alert"] { color: #ef9985; }
button { background: transparent; border: 1px solid #92a98a55; border-radius: 5px; color: #cfdbca; font-size: 13px; padding: 7px 12px; }
button:hover:enabled, button[aria-current="step"], button[aria-pressed="true"] { background: #cbb27c20; border-color: #cbb27c; color: #ecd2a0; }
button:disabled { opacity: .4; cursor: default; }
.catalog { flex: 1; min-height: 0; overflow: auto; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-content: start; align-items: start; gap: 18px; scrollbar-width: thin; }
.chapter { border: 1px solid #82957544; border-radius: 6px; padding: 13px 16px; }
.chapter h2 { display: flex; align-items: center; justify-content: space-between; margin-bottom: 6px; }
.record { width: 100%; display: flex; justify-content: space-between; text-align: left; border-color: transparent; border-bottom-color: #82957526; }
.record:last-child { border-bottom-color: transparent; }
.source { color: #829575; }
.session { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 340px); gap: 24px; }
.board-panel { min-width: 0; min-height: 0; display: flex; flex-direction: column; align-items: center; gap: 12px; }
.board-panel > svg { flex: 1; min-height: 0; max-height: 100%; width: 100%; }
.controls { justify-content: center; flex-wrap: wrap; width: 100%; }
.controls span { font-size: 13px; color: #dfc99d; min-width: 90px; text-align: center; }
.detail { min-height: 0; display: flex; flex-direction: column; gap: 14px; overflow: auto; }
.heading, .annotation, .variations { padding-bottom: 12px; border-bottom: 1px solid #82957544; }
.annotation p { margin-top: 6px; white-space: pre-wrap; }
.variations p { margin-top: 6px; }
.choices-list { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; margin-top: 8px; max-height: 148px; overflow: auto; }
.choices-list button { display: flex; flex-direction: column; align-items: flex-start; text-align: left; gap: 3px; }
.move-list { flex: 1; min-height: 130px; overflow: auto; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-content: start; gap: 5px; scrollbar-width: thin; }
.move-list button { display: flex; align-items: center; text-align: left; gap: 5px; padding: 6px; border-color: transparent; }
.move-list button:first-child { grid-column: 1 / -1; }
.move-list button[aria-current="step"] { border-color: #cbb27c; }
.move-list button small { flex-shrink: 0; }
.move-list button small:first-child { min-width: 16px; }
.move-list button span { flex: 1; }
@media (max-width: 760px) {
  .manuals { height: auto; min-height: var(--page-height); }
  .catalog, .session { grid-template-columns: 1fr; }
  .board-panel > svg { max-height: 65svh; }
  .move-list { max-height: 280px; }
}
</style>
