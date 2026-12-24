import type { ComponentChildren } from "preact";
import type { Answer } from "../data";

/** Shows what an answer holds, or why there is none. Old data stays when a newer read failed, and says so. */
export function Loaded<T>({
  answer,
  children,
}: {
  answer: Answer<T>;
  children: (data: T) => ComponentChildren;
}) {
  const { data, error, retry } = answer;
  return (
    <>
      {error && (
        <div class="failure trouble" role="alert">
          <p>{error.message}</p>
          <button type="button" class="button" onClick={retry}>
            Try again
          </button>
        </div>
      )}
      {data !== undefined ? children(data) : !error && <p class="loading">Loading…</p>}
    </>
  );
}
