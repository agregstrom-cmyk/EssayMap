import type {
  AutosavePayload,
  AutosaveResult,
  LibraryEntry,
  LibraryListing,
  LibrarySearchResult,
  RecoveryItem,
  VersionSummary,
} from "../ipc/client";

const DB_NAME = "essaymap_pwa_v1";
const DB_VERSION = 1;
const STORE_MAPS = "maps";
const STORE_VERSIONS = "versions";
const STORE_RECOVERIES = "recoveries";
const STORE_META = "meta";

interface StoredMapRecord {
  docId: string;
  title: string;
  path: string;
  nodeCount: number;
  savedAt: string;
  documentJson: string;
}

interface StoredVersionRecord extends VersionSummary {
  docId: string;
  documentJson: string;
}

interface MetaRecord {
  key: string;
  value: unknown;
}

export interface PwaStorageOptions {
  useMemoryOnly?: boolean;
}

export interface PwaStorage {
  autosaveMap(payload: AutosavePayload): Promise<AutosaveResult>;
  recordPendingRecovery(item: RecoveryItem): Promise<void>;
  listRecoveries(): Promise<RecoveryItem[]>;
  resolveRecovery(docId: string, action: "accept" | "discard"): Promise<void>;
  listVersions(docId: string): Promise<VersionSummary[]>;
  createVersion(
    docId: string,
    documentJson: string,
    trigger: "close" | "manual" | "preRestore",
    label?: string,
  ): Promise<VersionSummary>;
  restoreVersion(docId: string, versionId: string): Promise<{ documentJson: string }>;
  listLibrary(): Promise<LibraryListing>;
  addLibraryFolder(folderPath: string): Promise<LibraryListing>;
  searchLibrary(query: string): Promise<LibrarySearchResult[]>;
}

function countNodes(documentJson: string): number {
  try {
    const parsed = JSON.parse(documentJson) as { nodes?: unknown[] };
    return Array.isArray(parsed.nodes) ? parsed.nodes.length : 1;
  } catch {
    return 1;
  }
}

function extractSearchableNodes(
  documentJson: string,
): Array<{ id: string; text: string; note: string }> {
  try {
    const parsed = JSON.parse(documentJson) as {
      nodes?: Array<{
        id?: string;
        text?: string;
        noteRichText?: Array<{ text?: string }>;
      }>;
    };
    if (!Array.isArray(parsed.nodes)) {
      return [];
    }
    return parsed.nodes.map((node) => ({
      id: node.id ?? "root",
      text: node.text ?? "",
      note: Array.isArray(node.noteRichText)
        ? node.noteRichText.map((s) => s.text ?? "").join("")
        : "",
    }));
  } catch {
    return [];
  }
}

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, DB_VERSION);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(STORE_MAPS)) {
        db.createObjectStore(STORE_MAPS, { keyPath: "docId" });
      }
      if (!db.objectStoreNames.contains(STORE_VERSIONS)) {
        const store = db.createObjectStore(STORE_VERSIONS, { keyPath: "versionId" });
        store.createIndex("by_docId", "docId", { unique: false });
      }
      if (!db.objectStoreNames.contains(STORE_RECOVERIES)) {
        db.createObjectStore(STORE_RECOVERIES, { keyPath: "docId" });
      }
      if (!db.objectStoreNames.contains(STORE_META)) {
        db.createObjectStore(STORE_META, { keyPath: "key" });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("IndexedDB open failed"));
  });
}

function idbPut<T>(db: IDBDatabase, storeName: string, value: T): Promise<void> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(storeName, "readwrite");
    tx.objectStore(storeName).put(value);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error(`IndexedDB put failed on ${storeName}`));
  });
}

function idbGet<T>(db: IDBDatabase, storeName: string, key: IDBValidKey): Promise<T | undefined> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(storeName, "readonly");
    const req = tx.objectStore(storeName).get(key);
    req.onsuccess = () => resolve(req.result as T | undefined);
    req.onerror = () => reject(req.error ?? new Error(`IndexedDB get failed on ${storeName}`));
  });
}

function idbGetAll<T>(db: IDBDatabase, storeName: string): Promise<T[]> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(storeName, "readonly");
    const req = tx.objectStore(storeName).getAll();
    req.onsuccess = () => resolve((req.result as T[]) ?? []);
    req.onerror = () => reject(req.error ?? new Error(`IndexedDB getAll failed on ${storeName}`));
  });
}

function idbDelete(db: IDBDatabase, storeName: string, key: IDBValidKey): Promise<void> {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(storeName, "readwrite");
    tx.objectStore(storeName).delete(key);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error(`IndexedDB delete failed on ${storeName}`));
  });
}

function createMemoryBackend() {
  const maps = new Map<string, StoredMapRecord>();
  const versions = new Map<string, StoredVersionRecord>();
  const recoveries = new Map<string, RecoveryItem>();
  const meta = new Map<string, unknown>();

  return {
    async putMap(rec: StoredMapRecord) {
      maps.set(rec.docId, rec);
    },
    async getMap(docId: string) {
      return maps.get(docId);
    },
    async getAllMaps() {
      return Array.from(maps.values());
    },
    async putVersion(rec: StoredVersionRecord) {
      versions.set(rec.versionId, rec);
    },
    async getVersion(versionId: string) {
      return versions.get(versionId);
    },
    async getAllVersions() {
      return Array.from(versions.values());
    },
    async putRecovery(item: RecoveryItem) {
      recoveries.set(item.docId, item);
    },
    async getAllRecoveries() {
      return Array.from(recoveries.values());
    },
    async deleteRecovery(docId: string) {
      recoveries.delete(docId);
    },
    async getMeta<T>(key: string): Promise<T | undefined> {
      return meta.get(key) as T | undefined;
    },
    async putMeta(key: string, value: unknown) {
      meta.set(key, value);
    },
  };
}

function createIdbBackend() {
  let dbPromise: Promise<IDBDatabase> | null = null;
  const getDb = () => {
    if (!dbPromise) {
      dbPromise = openDatabase();
    }
    return dbPromise;
  };

  return {
    async putMap(rec: StoredMapRecord) {
      await idbPut(await getDb(), STORE_MAPS, rec);
    },
    async getMap(docId: string) {
      return idbGet<StoredMapRecord>(await getDb(), STORE_MAPS, docId);
    },
    async getAllMaps() {
      return idbGetAll<StoredMapRecord>(await getDb(), STORE_MAPS);
    },
    async putVersion(rec: StoredVersionRecord) {
      await idbPut(await getDb(), STORE_VERSIONS, rec);
    },
    async getVersion(versionId: string) {
      return idbGet<StoredVersionRecord>(await getDb(), STORE_VERSIONS, versionId);
    },
    async getAllVersions() {
      return idbGetAll<StoredVersionRecord>(await getDb(), STORE_VERSIONS);
    },
    async putRecovery(item: RecoveryItem) {
      await idbPut(await getDb(), STORE_RECOVERIES, item);
    },
    async getAllRecoveries() {
      return idbGetAll<RecoveryItem>(await getDb(), STORE_RECOVERIES);
    },
    async deleteRecovery(docId: string) {
      await idbDelete(await getDb(), STORE_RECOVERIES, docId);
    },
    async getMeta<T>(key: string): Promise<T | undefined> {
      const rec = await idbGet<MetaRecord>(await getDb(), STORE_META, key);
      return rec?.value as T | undefined;
    },
    async putMeta(key: string, value: unknown) {
      await idbPut<MetaRecord>(await getDb(), STORE_META, { key, value });
    },
  };
}

export function createPwaStorage(options: PwaStorageOptions = {}): PwaStorage {
  const canUseIdb =
    !options.useMemoryOnly && typeof indexedDB !== "undefined" && indexedDB !== null;
  const backend = canUseIdb ? createIdbBackend() : createMemoryBackend();
  let versionCounter = 0;

  async function appendRecent(docId: string): Promise<void> {
    const existing = (await backend.getMeta<string[]>("recents")) ?? [];
    const next = [docId, ...existing.filter((id) => id !== docId)].slice(0, 20);
    await backend.putMeta("recents", next);
  }

  return {
    async autosaveMap(payload: AutosavePayload): Promise<AutosaveResult> {
      const savedAt = new Date().toISOString();
      const safeTitle = payload.title.trim() || "Untitled essay";
      const record: StoredMapRecord = {
        docId: payload.docId,
        title: safeTitle,
        path: `Local Library/${safeTitle}.essaymap`,
        nodeCount: countNodes(payload.documentJson),
        savedAt,
        documentJson: payload.documentJson,
      };
      await backend.putMap(record);
      await appendRecent(payload.docId);
      return { status: "saved", savedAt };
    },

    async recordPendingRecovery(item: RecoveryItem): Promise<void> {
      await backend.putRecovery(item);
    },

    async listRecoveries(): Promise<RecoveryItem[]> {
      return backend.getAllRecoveries();
    },

    async resolveRecovery(docId: string, _action: "accept" | "discard"): Promise<void> {
      await backend.deleteRecovery(docId);
    },

    async listVersions(docId: string): Promise<VersionSummary[]> {
      const all = await backend.getAllVersions();
      return all
        .filter((v) => v.docId === docId)
        .sort((a, b) => b.timestamp.localeCompare(a.timestamp))
        .map(({ docId: _ignored, ...summary }) => summary);
    },

    async createVersion(
      docId: string,
      documentJson: string,
      trigger: "close" | "manual" | "preRestore",
      label?: string,
    ): Promise<VersionSummary> {
      versionCounter += 1;
      const versionId = `ver_${Date.now()}_${versionCounter}`;
      const record: StoredVersionRecord = {
        docId,
        versionId,
        timestamp: new Date().toISOString(),
        trigger,
        label,
        nodeCount: countNodes(documentJson),
        documentJson,
      };
      await backend.putVersion(record);
      const { docId: _ignored, ...summary } = record;
      return summary;
    },

    async restoreVersion(docId: string, versionId: string): Promise<{ documentJson: string }> {
      const target = await backend.getVersion(versionId);
      if (!target || target.docId !== docId) {
        throw new Error(`Version "${versionId}" not found for document "${docId}".`);
      }

      const current = await backend.getMap(docId);
      if (current) {
        await this.createVersion(docId, current.documentJson, "preRestore", "Auto pre-restore");
      }

      await this.autosaveMap({
        docId,
        title: current?.title ?? "Restored essay",
        documentJson: target.documentJson,
      });

      return { documentJson: target.documentJson };
    },

    async listLibrary(): Promise<LibraryListing> {
      const allMaps = await backend.getAllMaps();
      const customFolders = (await backend.getMeta<string[]>("customFolders")) ?? [];
      const recentIds = (await backend.getMeta<string[]>("recents")) ?? [];

      const byId = new Map<string, LibraryEntry>();
      for (const m of allMaps) {
        byId.set(m.docId, {
          docId: m.docId,
          title: m.title,
          path: m.path,
          nodeCount: m.nodeCount,
          savedAt: m.savedAt,
          documentJson: m.documentJson,
        });
      }

      const maps = Array.from(byId.values()).sort((a, b) =>
        a.title.toLowerCase().localeCompare(b.title.toLowerCase()),
      );
      const recents: LibraryEntry[] = [];
      for (const id of recentIds) {
        const found = byId.get(id);
        if (found) {
          recents.push(found);
        }
      }

      return {
        defaultFolder: "Browser Offline Library (IndexedDB)",
        customFolders,
        maps,
        recents,
      };
    },

    async addLibraryFolder(folderPath: string): Promise<LibraryListing> {
      const trimmed = folderPath.trim();
      const existing = (await backend.getMeta<string[]>("customFolders")) ?? [];
      if (trimmed && !existing.includes(trimmed)) {
        await backend.putMeta("customFolders", [...existing, trimmed]);
      }
      return this.listLibrary();
    },

    async searchLibrary(query: string): Promise<LibrarySearchResult[]> {
      const needle = query.trim().toLowerCase();
      if (!needle) {
        return [];
      }
      const allMaps = await backend.getAllMaps();
      const results: LibrarySearchResult[] = [];
      for (const map of allMaps) {
        for (const node of extractSearchableNodes(map.documentJson)) {
          const combined = `${node.text}\n${node.note}`;
          if (combined.toLowerCase().includes(needle)) {
            results.push({
              docId: map.docId,
              title: map.title,
              path: map.path,
              nodeId: node.id,
              snippet: node.text || node.note.slice(0, 120),
              documentJson: map.documentJson,
            });
            break;
          }
        }
      }
      return results;
    },
  };
}
