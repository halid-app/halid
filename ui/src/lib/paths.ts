// Paths as the platform writes them: `/` on macOS and Linux, `\` on Windows.

const separator = (path: string) => (path.includes('\\') && !path.includes('/') ? '\\' : '/');

export const fileIn = (folder: string, name: string) => folder.replace(/[\\/]+$/, '') + separator(folder) + name;

export const baseName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

export const parentOf = (path: string) => {
  const trimmed = path.replace(/[\\/]+$/, '');
  const i = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
  return i > 0 ? trimmed.slice(0, i) : trimmed;
};
