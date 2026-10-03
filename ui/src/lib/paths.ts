// Paths as the platform writes them: `/` on macOS and Linux, `\` on Windows.

/** The separator a path uses. */
const separator = (path: string) => (path.includes('\\') && !path.includes('/') ? '\\' : '/');

/** A file in a folder. */
export const fileIn = (folder: string, name: string) => folder.replace(/[\\/]+$/, '') + separator(folder) + name;

/** A path's last part: its file name. */
export const baseName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/** The folder a path is in. */
export const parentOf = (path: string) => {
  const trimmed = path.replace(/[\\/]+$/, '');
  const i = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
  return i > 0 ? trimmed.slice(0, i) : trimmed;
};
