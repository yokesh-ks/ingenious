/** Saves a file the host sent, under the name given, through the browser's download. */
export function saveBlob(file: Blob, name: string) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = name;
  link.click();
  URL.revokeObjectURL(link.href);
}
