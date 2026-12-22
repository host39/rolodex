export const readText = (file: File, limit: number) => {
  if (file.size > limit) throw Error("Choose a Smaller File");
  return file.text();
};

/** Hands a file to the person, readable by everyone who gets it. */
export function saveFile(name: string, content: BlobPart) {
  // Never the stored type, so that no browser opens a page that hides in a file.
  const href = URL.createObjectURL(new Blob([content], { type: "application/octet-stream" }));
  const anchor = document.createElement("a");
  anchor.href = href;
  anchor.download = name;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(href), 5000);
}
