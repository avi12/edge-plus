<script lang="ts">
  import CardDescription from "./CardDescription.svelte";
  import CardFrame from "./CardFrame.svelte";
  import CardTitle from "./CardTitle.svelte";
  import FeatureChip from "./FeatureChip.svelte";
  import type { CardView, Feature } from "#src/protocol.g.ts";
  import { edgeLead } from "#src/window/wording/shared-wording.ts";
  import { StackPanel } from "winui-svelte/components";

  interface Props {
    cardOf: (key: Feature) => CardView;
  }

  const { cardOf }: Props = $props();

  const companies = $derived([
    {
      name: "Google",
      card: cardOf("googleVoices")
    },
    {
      name: "Anthropic",
      card: cardOf("claudeVoices")
    },
    {
      name: "OpenAI",
      card: cardOf("chatgptVoices")
    }
  ]);
  const note = $derived(holdNote());

  // None of these needs another feature, so what holds one is the version of Edge.
  function holdNote() {
    const held = companies.flatMap(({ name, card: { hold } }) => {
      const isHeldByEdge = hold !== null && hold.kind !== "needs";
      return isHeldByEdge ? [{
        name,
        edge: hold.edge
      }] : [];
    });
    const [first] = held;
    if (first === undefined) {
      return "";
    }

    const names = new Intl.ListFormat("en").format(held.map(({ name }) => name));
    return `${edgeLead(first.edge)} The voices of ${names} are unavailable until Edge+ supports this version.`;
  }
</script>

<CardFrame glyph="ReadOutLoud" {note}>
  <CardTitle>Voices for Read Aloud</CardTitle>
  <CardDescription>
    Adds the voices of the companies you choose to Edge's Read Aloud: pick one under Provider in its voice
    options. The text being read goes to a company only while one of its voices is picked. When it can't
    read, a Microsoft voice reads on, and the text goes to Microsoft then. Live, no restart. Open Edge first.
  </CardDescription>
  {#snippet body()}
    <StackPanel class="choice">
      <StackPanel class="chips">
        {#each companies as { name, card } (card.key)}
          <FeatureChip {card}>{name}</FeatureChip>
        {/each}
      </StackPanel>
      <CardDescription>
        Anthropic (Claude) and OpenAI (ChatGPT) read under your own account, with no tab opened for it: sign in
        to claude.ai or chatgpt.com in Edge first. The OpenAI voice you pick is also set in your ChatGPT
        account. Both are unofficial and can stop working. Anthropic's terms do not allow automated access, and
        OpenAI's may not.
      </CardDescription>
    </StackPanel>
  {/snippet}
</CardFrame>

<style>
  .choice {
    gap: 12px;
  }

  .chips {
    flex-direction: row;
    gap: 8px;
  }
</style>
