import { isPicture, sizeWords } from "../files";
import type { Attachment, AttachmentId } from "../wire";
import { FileIcon } from "./icons";

/** The files of a post, or of one that is being written, which can still be taken out. */
export function Attachments({
  files,
  coming = [],
  onRemove,
}: {
  files: readonly Attachment[];
  /** The names of those that are still on their way to the server. */
  coming?: readonly string[];
  onRemove?: (id: AttachmentId) => void;
}) {
  if (files.length + coming.length === 0) return null;
  return (
    <ul class={onRemove ? "attachments small" : "attachments"} aria-label="Files">
      {files.map((file) => (
        <li key={file.id}>
          <OneFile file={file} />
          {onRemove && (
            <button
              type="button"
              class="attachment-remove"
              aria-label={`Take out ${file.name}`}
              onClick={() => onRemove(file.id)}
            >
              ×
            </button>
          )}
        </li>
      ))}
      {coming.map((name, index) => (
        <li key={`${index} ${name}`}>
          <span class="attachment gone">
            <FileIcon />
            <span class="attachment-name">{name}</span>
            <span class="quiet">Uploading…</span>
          </span>
        </li>
      ))}
    </ul>
  );
}

function OneFile({ file }: { file: Attachment }) {
  const { id, name, size, removed_at: removed } = file;
  if (removed !== null) {
    return (
      <span class="attachment gone">
        <FileIcon />
        <span class="attachment-name">{name}</span>
        <span class="quiet">No longer kept</span>
      </span>
    );
  }
  const url = `/api/v1/attachments/${id}`;
  // A picture opens in a tab of its own. Everything else is saved.
  const leads = isPicture(file)
    ? { target: "_blank", rel: "noopener noreferrer", title: `Open ${name}` }
    : { download: name, title: `Save ${name}` };
  return (
    <a class="attachment" href={url} {...leads}>
      {isPicture(file) ? <img src={url} alt="" /> : <FileIcon />}
      <span class="attachment-name">{name}</span>
      <span class="quiet">{sizeWords(size)}</span>
    </a>
  );
}
