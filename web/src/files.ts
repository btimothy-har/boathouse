import type { Attachment, AttachmentType } from "./wire";

/** What the server takes. Checked here too, so that nobody waits for a file that is refused at its end. */
export const LARGEST = 10 * 1024 * 1024;
export const MOST = 10;

export function sizeWords(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kilobytes = bytes / 1024;
  if (Math.round(kilobytes) < 1024) return `${Math.round(kilobytes)} KB`;
  return `${(kilobytes / 1024).toFixed(1)} MB`;
}

/** Pictures that a browser draws without running anything in them. */
const PICTURES: readonly AttachmentType[] = ["image/png", "image/jpeg", "image/gif", "image/webp"];
export const isPicture = ({ type }: Pick<Attachment, "type">) => PICTURES.includes(type);

/** Why a file cannot go with a post that has `already` files, or `null` when it can. */
export function whyNot(
  { name, size }: Pick<File, "name" | "size">,
  already: number,
): string | null {
  if (already >= MOST) return `A message takes at most ${MOST} files.`;
  if (size === 0) return `${name} is empty, or a folder.`;
  if (size > LARGEST) return `${name} is larger than ${sizeWords(LARGEST)}.`;
  return null;
}
