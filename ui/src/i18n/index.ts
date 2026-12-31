import enGbStrings from "./en-GB.json";

export type TranslationParams = Record<string, string | number>;
export type TranslationCatalogue = Record<string, Record<string, string>>;

export const enGbCatalogue: TranslationCatalogue = enGbStrings;

function resolveKey(key: string, params?: TranslationParams): string | undefined {
  const [namespace, ...rest] = key.split(".");
  if (!namespace || rest.length === 0) {
    return undefined;
  }
  const entryKey = rest.join(".");
  const section = enGbCatalogue[namespace];
  if (!section) {
    return undefined;
  }

  if (params && typeof params.count === "number") {
    const pluralSuffix = params.count === 1 ? "_one" : "_other";
    const pluralMatch = section[`${entryKey}${pluralSuffix}`];
    if (pluralMatch !== undefined) {
      return pluralMatch;
    }
  }

  return section[entryKey];
}

export function t(key: string, params?: TranslationParams): string {
  const template = resolveKey(key, params);
  if (template === undefined) {
    return key;
  }

  if (!params) {
    return template;
  }

  return template.replace(/\{\{(\w+)\}\}/g, (_match, token: string) => {
    const value = params[token];
    return value === undefined ? `{{${token}}}` : String(value);
  });
}
