import { ask, onPhone } from "@web/phone";
import type { Media } from "@web/types";

const MAX_BYTES = 12 * 1024 * 1024;

export const readText = (file: File, limit: number) => {
  if (file.size > limit) throw Error("Choose a Smaller File");
  return file.text();
};

async function toBase64(blob: Blob) {
  const url = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(Error("Cannot Read This File"));
    reader.readAsDataURL(blob);
  });
  return url.slice(url.indexOf(",") + 1);
}

export async function readMedia(file: File): Promise<Media> {
  // A record holds 16 MiB in all, and base64 makes a file a third larger.
  if (file.size > MAX_BYTES) throw Error("Choose a File Under 12 MB");
  if (!file.size) throw Error("This File Is Empty");
  return {
    name: file.name,
    mime: file.type || "application/octet-stream",
    data: await toBase64(file),
  };
}

export async function saveJson(name: string, value: unknown) {
  const mime = "application/json";
  const file = new Blob([JSON.stringify(value)], { type: mime });
  if (onPhone) {
    await ask("save", { name, mime, data: await toBase64(file) });
    return;
  }
  const href = URL.createObjectURL(file);
  const anchor = document.createElement("a");
  anchor.href = href;
  anchor.download = name;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(href), 5000);
}
