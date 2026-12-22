import { ask, onPhone } from "@web/phone";
import type { Media } from "@web/types";

const MAX_BYTES = 12 * 1024 * 1024;

export const readText = (file: File, limit: number) => {
  if (file.size > limit) throw Error("Choose a Smaller File");
  return file.text();
};

export async function readMedia(file: File): Promise<Media> {
  // A record holds 16 MiB in all, and base64 makes a file a third larger.
  if (file.size > MAX_BYTES) throw Error("Choose a File Under 12 MB");
  if (!file.size) throw Error("This File Is Empty");
  const url = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(Error("Cannot Read This File"));
    reader.readAsDataURL(file);
  });
  return {
    name: file.name,
    mime: file.type || "application/octet-stream",
    data: url.slice(url.indexOf(",") + 1),
  };
}

export async function saveFile(name: string, text: string) {
  if (onPhone) {
    await ask("save", { name, text });
    return;
  }
  const href = URL.createObjectURL(new Blob([text], { type: "application/json" }));
  const anchor = document.createElement("a");
  anchor.href = href;
  anchor.download = name;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(href), 5000);
}
