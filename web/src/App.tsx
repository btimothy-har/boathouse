import { useCallback, useEffect, useState } from "preact/hooks";
import { checkSignIn, queries, useFeed, useFeedStatus, useQuery, useSignIn } from "./data";
import { BOARD, hrefTo, type Route, sectionOf, useRoute } from "./route";
import { SignInPage } from "./SignIn";
import { Empty, Page, Shell } from "./ui/Shell";
import { AgentsView } from "./views/Agents";
import { BoardView } from "./views/Board";
import { ChannelsView } from "./views/Channels";
import { FileTicketView } from "./views/FileTicket";
import { PlanPage } from "./views/Plan";
import { TicketPage } from "./views/Ticket";
import { WaitingView } from "./views/Waiting";
import { unreadIn } from "./words";

const TITLES: Partial<Record<Route["view"], string>> = {
  waiting: "Waiting on you",
  channels: "Channels",
  board: "Board",
  file: "File a ticket",
  agents: "Agents",
  unknown: "Not found",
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
  const conversations = useQuery(queries.conversations()).data?.conversations ?? [];
  const waiting = useQuery(queries.waiting()).data;

  useEffect(() => {
    // Conversations and tickets name themselves once they are read.
    const title = TITLES[route.view];
    if (title) document.title = `${title} · Boathouse`;
  }, [route.view]);

  return (
    <Shell
      section={sectionOf(route)}
      unread={unreadIn(conversations)}
      waiting={waiting ? waiting.asks.length + waiting.plans.length + waiting.agents.length : 0}
      notice={feed === "lost" ? "Connection lost. What you see may be out of date." : null}
    >
      <View route={route} />
    </Shell>
  );
}

function View({ route }: { route: Route }) {
  switch (route.view) {
    case "board":
      return (
        <BoardView
          place={route.place}
          label={route.label}
          agent={route.agent}
          closed={route.closed}
        />
      );
    case "channels":
      return <ChannelsView conversation={route.conversation} />;
    case "file":
      return <FileTicketView place={route.place} />;
    case "ticket":
      return (
        <TicketPage
          key={`${route.place} ${route.number}`}
          place={route.place}
          number={route.number}
          back={hrefTo({ ...BOARD, place: route.place })}
        />
      );
    case "agents":
      return <AgentsView agent={route.agent} />;
    case "plan":
      return <PlanPage key={route.plan} id={route.plan} />;
    case "waiting":
      return <WaitingView />;
    case "unknown":
      return (
        <Page title="Not found">
          <Empty title="There is no page at this address">
            <a href={hrefTo(BOARD)}>Open the board</a>
          </Empty>
        </Page>
      );
  }
}
