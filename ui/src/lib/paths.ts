// Paths as the platform writes them: `/` on macOS and Linux, `\` on Windows.

export const baseName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

export const parentOf = (path: string) => {
  const trimmed = path.replace(/[\\/]+$/, '');
  const i = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
  return i > 0 ? trimmed.slice(0, i) : trimmed;
};
