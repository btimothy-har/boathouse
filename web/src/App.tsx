import { useEffect } from "preact/hooks";
import { hrefTo, type Route, type Section, useRoute } from "./route";
import { Empty, Page, Shell } from "./ui/Shell";

const TITLES: Record<Section, string> = {
  waiting: "Waiting on you",
  channels: "Channels",
  board: "Board",
  agents: "Agents",
};

export function App() {
  const route = useRoute();
  const title = route.view === "unknown" ? "Not found" : TITLES[route.view];

  useEffect(() => {
    document.title = `${title} · Boathouse`;
  }, [title]);

  return (
    <Shell section={route.view === "unknown" ? null : route.view}>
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
