/** A remote number stands for any one of the letters printed on its key. */
export const letters = ['', '', 'abc', 'def', 'ghi', 'jkl', 'mno', 'pqrs', 'tuv', 'wxyz'];

export function matches(words: string[], prefix: string): string[] {
  return words.filter((word) =>
    [...prefix].every((key, i) => i < word.length && (letters[Number(key)]?.includes(word[i]) ?? key === word[i])),
  );
}
