// Single components on a page of their own, for the browser tests. It is never part of the app.
import { render } from "preact";
import { useState } from "preact/hooks";
import { Markdown } from "../../src/markdown";
import { hrefTo, useRoute } from "../../src/route";
import "../../src/styles.css";
import { Composer } from "../../src/ui/Composer";
import { Page, Shell, Split } from "../../src/ui/Shell";

const SAMPLE = `## Plan
Move the **queue** first, see [the notes](https://example.com/notes).

- [x] write the test
- [ ] fix \`arrange\`
  - and its caller

| Step | Result of a rather long column that has to scroll on a phone | Time |
| --- | --- | ---: |
| 1 | passed | 12 |

\`\`\`sh
cargo test --locked --workspace --all-features -- --nocapture some_very_long_test_name_here
\`\`\`
<b onclick="window.hacked = true">not markup</b>`;

function Pieces() {
  const route = useRoute();
  const open = route.view === "channels" ? route.conversation : null;
  const [sent, setSent] = useState<{ text: string; key: string }[]>([]);

  async function send(text: string, key: string) {
    if (text === "refuse") throw new Error("This channel is archived. Open it again first.");
    setSent((before) => [...before, { text, key }]);
    if (text === "lose the answer") throw new Error("Boathouse did not answer. Try again.");
  }

  return (
    <Shell section="channels">
      <Split
        name="Conversations"
        list={
          <ul>
            {[1, 2].map((id) => (
              <li key={id}>
                <a href={hrefTo({ view: "channels", conversation: id })}>Conversation {id}</a>
              </li>
            ))}
          </ul>
        }
      >
        {open && (
          <Page
            title={`Conversation ${open}`}
            back={hrefTo({ view: "channels", conversation: null })}
            foot={<Composer draft={`conversation:${open}`} label="Write a post" onSend={send} />}
          >
            <Markdown text={SAMPLE} />
            <ol aria-label="Sent">
              {sent.map((post, index) => (
                <li key={`${post.key}-${index}`} data-key={post.key}>
                  {post.text}
                </li>
              ))}
            </ol>
          </Page>
        )}
      </Split>
    </Shell>
  );
}

const root = document.getElementById("app");
if (root) render(<Pieces />, root);
