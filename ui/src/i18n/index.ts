// M0 TDD stub — real UK English catalogue & helper implemented after failing tests.

export type TranslationParams = Record<string, string | number>;

export const enGbCatalogue: Record<string, Record<string, string>> = {};

export function t(_key: string, _params?: TranslationParams): string {
  throw new Error("M0 TDD: implement t() after failing tests");
}
