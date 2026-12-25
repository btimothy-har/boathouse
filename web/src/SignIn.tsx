import { useEffect, useLayoutEffect, useState } from "preact/hooks";
import { checkSignIn } from "./data";
import { useTitle } from "./ui/title";

/** Whether the page was opened by a sign-in link that did not work. Read once, then taken out of the address. */
function takeFailedLink(): boolean {
  const url = new URL(location.href);
  if (url.searchParams.get("sign-in") !== "failed") return false;
  url.searchParams.delete("sign-in");
  history.replaceState(history.state, "", url);
  return true;
}

export function SignInPage() {
  const [failed, setFailed] = useState(false);
  const [trouble, setTrouble] = useState<string | null>(null);

  useTitle("Sign in");
  useLayoutEffect(() => setFailed(takeFailedLink()), []);
  useEffect(() => {
    // The link may have been opened in another tab.
    const look = () => void checkSignIn().catch(() => {});
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, []);

  async function check() {
    setTrouble(null);
    try {
      await checkSignIn();
      setTrouble("This browser is not signed in yet.");
    } catch (error) {
      setTrouble((error as Error).message);
    }
  }

  return (
    <main class="gate">
      <h1>Sign in to Boathouse</h1>
      {failed && (
        <p class="failure" role="alert">
          That link has been used already or is too old. Get a new one.
        </p>
      )}
      <p>
        On the machine that Boathouse runs on, <code>boathouse web</code> signs a browser in. For a
        phone or another computer, <code>boathouse link</code> with the address of this page prints
        a link to open here. A link works once, for ten minutes.
      </p>
      <p>
        The address of this page is <code>{location.origin}</code>.
      </p>
      <button type="button" class="button" onClick={() => void check()}>
        I have opened the link
      </button>
      {trouble && <p role="status">{trouble}</p>}
    </main>
  );
}
