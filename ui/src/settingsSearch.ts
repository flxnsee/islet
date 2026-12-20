/** Finding a setting by what it is called, or by another word for it. */

/** `text` without capitals, accents and extra spaces, to compare words. */
export function fold(text: string): string {
  return text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim();
}

/** Whether every word of `query` is somewhere in `text`, in any order. */
export function matches(text: string, query: string): boolean {
  const where = fold(text);
  return fold(query)
    .split(" ")
    .every((word) => where.includes(word));
}
