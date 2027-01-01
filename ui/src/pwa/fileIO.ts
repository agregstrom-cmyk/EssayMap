export interface FileSystemWritableLike {
  write(data: Uint8Array | Blob | string): Promise<void>;
  close(): Promise<void>;
}

export interface FileSystemFileHandleLike {
  name: string;
  createWritable(): Promise<FileSystemWritableLike>;
  getFile(): Promise<File>;
}

export interface FsaWindowLike {
  showSaveFilePicker?: (options: {
    suggestedName?: string;
    types?: Array<{
      description?: string;
      accept: Record<string, string[]>;
    }>;
  }) => Promise<FileSystemFileHandleLike>;
  showOpenFilePicker?: (options: {
    multiple?: boolean;
    types?: Array<{
      description?: string;
      accept: Record<string, string[]>;
    }>;
  }) => Promise<FileSystemFileHandleLike[]>;
}

export interface LaunchQueueLike {
  setConsumer(
    consumer: (params: { files: FileSystemFileHandleLike[] }) => void,
  ): void;
}

export interface SaveBinaryFileOptions {
  suggestedName: string;
  mimeType: string;
  extension: string;
  description: string;
  bytes: Uint8Array;
  existingHandle?: FileSystemFileHandleLike;
  fsaWindow?: FsaWindowLike;
  urlApi?: Pick<typeof URL, "createObjectURL" | "revokeObjectURL">;
}

export interface SaveBinaryFileResult {
  filename: string;
  handle?: FileSystemFileHandleLike;
}

export interface OpenBinaryFileOptions {
  extension: string;
  mimeType: string;
  description: string;
  fsaWindow?: FsaWindowLike;
}

export interface OpenedBinaryFile {
  filename: string;
  bytes: Uint8Array;
  handle?: FileSystemFileHandleLike;
}

export function sanitiseFilenameStem(title: string): string {
  const cleaned = title
    .trim()
    .replace(/[<>:"/\\|?*\u0000-\u001f]+/g, "_")
    .replace(/\s+/g, " ")
    .slice(0, 80);
  return cleaned || "Untitled essay";
}

export async function saveBinaryFile(
  options: SaveBinaryFileOptions,
): Promise<SaveBinaryFileResult> {
  const win: FsaWindowLike =
    options.fsaWindow ?? (typeof window !== "undefined" ? (window as unknown as FsaWindowLike) : {});

  let handle = options.existingHandle;
  if (!handle && typeof win.showSaveFilePicker === "function") {
    handle = await win.showSaveFilePicker({
      suggestedName: options.suggestedName,
      types: [
        {
          description: options.description,
          accept: { [options.mimeType]: [options.extension] },
        },
      ],
    });
  }

  if (handle) {
    const writable = await handle.createWritable();
    await writable.write(options.bytes);
    await writable.close();
    return { filename: handle.name || options.suggestedName, handle };
  }

  // Fallback for browsers without File System Access API: trigger a local Blob download.
  const urlApi = options.urlApi ?? URL;
  const copy = new Uint8Array(options.bytes.byteLength);
  copy.set(options.bytes);
  const blob = new Blob([copy.buffer], { type: options.mimeType });
  const objectUrl = urlApi.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = objectUrl;
  anchor.download = options.suggestedName;
  anchor.style.display = "none";
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  setTimeout(() => urlApi.revokeObjectURL(objectUrl), 1000);
  return { filename: options.suggestedName };
}

export async function openBinaryFile(
  options: OpenBinaryFileOptions,
): Promise<OpenedBinaryFile | null> {
  const win: FsaWindowLike =
    options.fsaWindow ?? (typeof window !== "undefined" ? (window as unknown as FsaWindowLike) : {});

  if (typeof win.showOpenFilePicker === "function") {
    const handles = await win.showOpenFilePicker({
      multiple: false,
      types: [
        {
          description: options.description,
          accept: { [options.mimeType]: [options.extension] },
        },
      ],
    });
    const handle = handles[0];
    if (!handle) {
      return null;
    }
    const file = await handle.getFile();
    const bytes = new Uint8Array(await file.arrayBuffer());
    return { filename: file.name, bytes, handle };
  }

  // Fallback: transient file input element.
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = `${options.extension},${options.mimeType}`;
    input.style.display = "none";
    input.onchange = async () => {
      const file = input.files?.[0];
      input.remove();
      if (!file) {
        resolve(null);
        return;
      }
      const bytes = new Uint8Array(await file.arrayBuffer());
      resolve({ filename: file.name, bytes });
    };
    input.oncancel = () => {
      input.remove();
      resolve(null);
    };
    document.body.appendChild(input);
    input.click();
  });
}

export function registerLaunchQueueHandler(
  onFileOpened: (opened: OpenedBinaryFile) => void,
  launchQueueOverride?: LaunchQueueLike,
): void {
  const queue =
    launchQueueOverride ??
    (typeof window !== "undefined"
      ? ((window as unknown as { launchQueue?: LaunchQueueLike }).launchQueue ?? undefined)
      : undefined);

  if (!queue || typeof queue.setConsumer !== "function") {
    return;
  }

  queue.setConsumer((launchParams) => {
    if (!launchParams?.files?.length) {
      return;
    }
    for (const handle of launchParams.files) {
      void handle.getFile().then(async (file) => {
        const bytes = new Uint8Array(await file.arrayBuffer());
        onFileOpened({ filename: file.name, bytes, handle });
      });
    }
  });
}
