export interface RegisterSwOptions {
  serviceWorker?: ServiceWorkerContainer;
  isSecureContext?: boolean;
}

export async function registerServiceWorker(
  options: RegisterSwOptions = {},
): Promise<boolean> {
  const sw =
    options.serviceWorker !== undefined
      ? options.serviceWorker
      : typeof navigator !== "undefined"
        ? navigator.serviceWorker
        : undefined;
  const secure =
    options.isSecureContext !== undefined
      ? options.isSecureContext
      : typeof window !== "undefined"
        ? window.isSecureContext
        : false;

  if (!sw || !secure) {
    return false;
  }

  try {
    await sw.register("./sw.js", { scope: "./" });
    return true;
  } catch {
    return false;
  }
}
