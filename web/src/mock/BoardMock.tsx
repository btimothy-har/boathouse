import { useState } from "preact/hooks";
import { type BoardRoute, hrefTo, type OpenTicket, parseRoute } from "../route";
import { BoardView } from "../views/Board";
import type { AgentId, WorksiteKey } from "../wire";
import { AgentsDock, AgentsToggle, usePanel } from "./AgentsDock";

/** The board with the agents of its worksite on the right, in turns with a ticket. */
export function BoardMock({ board, open }: { board: BoardRoute; open: OpenTicket | null }) {
  const [panel, setPanel] = usePanel("board");
  const { worksite } = board;
  // For the mock alone it is not in the address, as it is in Channels.
  const [chosen, setChosen] = useState<{ agent: AgentId; on: WorksiteKey | null } | null>(null);
  const agent = chosen && chosen.on === worksite ? chosen.agent : null;
  const shown = panel && !open;
  const back = hrefTo(board);
  const toggle = () => {
    setPanel(!shown);
    if (shown) setChosen(null);
    if (open) location.hash = back;
  };

  const beside = (event: MouseEvent) => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey) return;
    const link = event.target instanceof Element && event.target.closest("a");
    if (!link || link.origin !== location.origin || link.dataset.leaves) return;
    const route = parseRoute(link.hash);
    if (route.view === "agents" && route.agent) {
      event.preventDefault();
      setPanel(true);
      setChosen({ agent: route.agent, on: worksite });
      if (open) location.hash = back;
    } else if (link.matches(".page-back") && shown) {
      event.preventDefault();
      setChosen(null);
    }
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only changes where the links inside lead
    // biome-ignore lint/a11y/useKeyWithClickEvents: a key on a link is a click
    <div class={panel ? "board-mock with-agents" : "board-mock"} onClick={beside}>
      <BoardView
        board={board}
        open={open}
        tools={<AgentsToggle worksite={worksite} on={shown} onToggle={toggle} />}
        dock={
          shown && <AgentsDock worksite={worksite} agent={agent} back={back} onClose={toggle} />
        }
      />
    </div>
  );
}
