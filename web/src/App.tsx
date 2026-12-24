import { useCallback, useEffect, useState } from "preact/hooks";
import { checkSignIn, useFeed, useFeedStatus, useSignIn } from "./data";
import { hrefTo, type Route, type Section, useRoute } from "./route";
import { SignInPage } from "./SignIn";
import { Empty, Page, Shell } from "./ui/Shell";

const TITLES: Record<Section, string> = {
  waiting: "Waiting on you",
  channels: "Channels",
  board: "Board",
  agents: "Agents",
};

export function App() {
  const signIn = useSignIn();
  if (signIn === "unknown") return <Knock />;
  if (signIn === "out") return <SignInPage />;
  return <Workspace />;
}

/** Shown until the server has said whether this browser is signed in. */
function Knock() {
  const [trouble, setTrouble] = useState<string | null>(null);
  const knock = useCallback(() => {
    checkSignIn().catch((error: Error) => setTrouble(error.message));
  }, []);
  useEffect(() => {
    knock();
    const timer = setInterval(knock, 3000);
    return () => clearInterval(timer);
  }, [knock]);
  if (!trouble) return null;
  return (
    <main class="gate">
      <h1>Boathouse is not there</h1>
      <p role="alert">{trouble}</p>
      <p>This page looks for it again by itself.</p>
    </main>
  );
}

function Workspace() {
  useFeed();
  const feed = useFeedStatus();
  const route = useRoute();
  const title = route.view === "unknown" ? "Not found" : TITLES[route.view];

  useEffect(() => {
    document.title = `${title} · Boathouse`;
  }, [title]);

  return (
    <Shell
      section={route.view === "unknown" ? null : route.view}
      notice={feed === "lost" ? "Connection lost. What you see may be out of date." : null}
    >
      <Page title={title}>
        <View route={route} />
      </Page>
    </Shell>
  );
}

function View({ route }: { route: Route }) {
  if (route.view === "unknown") {
    return (
      <Empty title="There is no page at this address">
        <a href={hrefTo({ view: "board" })}>Open the board</a>
      </Empty>
    );
  }
  return <Empty title="Not built yet">This view comes with a later step of the build.</Empty>;
}
