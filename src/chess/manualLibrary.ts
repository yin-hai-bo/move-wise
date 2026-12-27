import { parseManual, type ManualGame } from "./manual.ts";
import { parseXqf } from "./xqf.ts";
import { invoke, isTauri } from "@tauri-apps/api/core";

export interface ManualBook {
  name: string;
  games: ManualGame[];
}

export interface ManualLibrary {
  directory: string;
  books: ManualBook[];
}

interface DiskLibrary {
  directory: string;
  books: string;
}

function sortBook(book: ManualBook) {
  book.games.sort((a, b) => (a.sourceFile ?? a.title).localeCompare(b.sourceFile ?? b.title, "zh-CN", { numeric: true }));
  return book;
}

function readDiskLibrary(library: DiskLibrary): ManualLibrary {
  const books: ManualBook[] = JSON.parse(library.books);
  return { directory: library.directory, books: books.map(sortBook).sort((a, b) => a.name.localeCompare(b.name, "zh-CN")) };
}

export async function readManualLibrary(): Promise<ManualLibrary> {
  if (!isTauri()) return { directory: "", books: await readManualBooks() };
  return readDiskLibrary(await invoke<DiskLibrary>("manual_library_load"));
}

export async function selectManualLibraryDirectory(reset: boolean): Promise<ManualLibrary> {
  return readDiskLibrary(await invoke<DiskLibrary>("manual_library_select_directory", { reset }));
}

export interface ImportFailure {
  file: string;
  reason: string;
}

export type ImportFile = Pick<File, "name" | "webkitRelativePath" | "arrayBuffer">;

export async function readXqfFiles(files: ImportFile[], progress?: (completed: number) => void) {
  const games: ManualGame[] = [];
  const failures: ImportFailure[] = [];
  const paths = files.filter(file => /\.xqf$/i.test(file.name)).map(file => ({
    file, path: file.webkitRelativePath?.split("/").slice(1).join("/") || file.name,
  })).sort((a, b) => a.path.localeCompare(b.path, "zh-CN", { numeric: true }));
  for (const { file, path } of paths) {
    const chapter = path.split("/").slice(0, -1).join(" / ") || "未分章";
    try {
      const game = parseXqf(new Uint8Array(await file.arrayBuffer()), path, chapter);
      parseManual(game);
      games.push(game);
    } catch (cause) {
      failures.push({ file: path, reason: cause instanceof Error ? cause.message : String(cause) });
    }
    progress?.(games.length + failures.length);
  }
  return { games, failures };
}

export function mergeManualBook(name: string, existing: ManualBook | undefined, games: ManualGame[]) {
  const records = [...(existing?.games ?? [])];
  const known = new Set(records.map(game => JSON.stringify(game)));
  for (const game of games) {
    const key = JSON.stringify(game);
    if (known.has(key)) continue;
    records.push(game);
    known.add(key);
  }
  records.sort((a, b) => (a.sourceFile ?? a.title).localeCompare(b.sourceFile ?? b.title, "zh-CN", { numeric: true }));
  const added = records.length - (existing?.games.length ?? 0);
  return { book: { name, games: records }, added, duplicates: games.length - added };
}

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open("movewise-manual-library", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("books", { keyPath: "name" });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
    request.onblocked = () => reject(new Error("棋书库正在其他窗口中使用。"));
  });
}

export async function readManualBooks(): Promise<ManualBook[]> {
  const db = await openDatabase();
  try {
    return await new Promise((resolve, reject) => {
      const request = db.transaction("books").objectStore("books").getAll();
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
  } finally { db.close(); }
}

export async function saveManualBook(name: string, games: ManualGame[], directory?: string): Promise<ReturnType<typeof mergeManualBook>> {
  if (isTauri()) {
    const result = await invoke<{ book: string; added: number; duplicates: number }>("manual_library_import", {
      folder: directory, book: JSON.stringify({ name, games }),
    });
    return { ...result, book: sortBook(JSON.parse(result.book)) };
  }
  const db = await openDatabase();
  try {
    return await new Promise((resolve, reject) => {
      const transaction = db.transaction("books", "readwrite");
      const store = transaction.objectStore("books");
      let result: ReturnType<typeof mergeManualBook>;
      const request = store.get(name);
      request.onsuccess = () => {
        result = mergeManualBook(name, request.result, games);
        store.put(result.book);
      };
      transaction.oncomplete = () => resolve(result);
      transaction.onabort = () => reject(transaction.error ?? new Error("无法保存棋书。"));
    });
  } finally { db.close(); }
}
