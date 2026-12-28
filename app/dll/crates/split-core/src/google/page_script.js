(PageTask, request) => {
  // Runs in a page of gemini.google.com, in a world of its own. It asks for the voices as Gemini's
  // own picker does, with one batched call, and does nothing else: it never picks a voice, writes a
  // setting or sends a text. The network code adds the cookies; nothing here reads them.
  const listCall = "ehqUIc";
  // The list differs by language. For English it is the one Gemini Live's picker shows; for none, two
  // of those voices are missing and two others are named in their place.
  const listLanguage = "en";
  const callAddress = "/_/BardChatUi/data/batchexecute";
  // The site's app, which holds what its calls have to carry. Our own page is not the app, and our
  // world could not see the app's variables if it were.
  const appAddress = "/app";
  // The names Google gives them. The first is there for a signed-in account only.
  const PageValue = { requestToken: "SNlM0e", session: "FdrFJe", build: "cfb2h" };
  const { outcomes } = request;

  const pageValue = (html, name) => {
    const [, text] = html.match(new RegExp(`"${name}":("(?:[^"\\\\]|\\\\.)*")`)) ?? [];
    return text ? JSON.parse(text) : "";
  };

  return class VoiceList extends PageTask {
    #voices = null;
    // They stay in here: they have no way out but a request to the site.
    #values = null;

    takeNews() {
      const news = { voices: this.#voices };
      this.#voices = null;
      return news;
    }

    async takeStep() {
      if (!this.#values) {
        await this.#readValues();
        return;
      }
      const { session, build, requestToken } = this.#values;
      const query = new URLSearchParams({
        rpcids: listCall,
        "source-path": appAddress,
        bl: build,
        "f.sid": session,
        hl: listLanguage,
        rt: "c",
      });
      const calls = [[[listCall, JSON.stringify([listLanguage]), null, "generic"]]];
      const response = await fetch(`${callAddress}?${query}`, {
        method: "POST",
        credentials: "include",
        redirect: "error",
        body: new URLSearchParams({ "f.req": JSON.stringify(calls), at: requestToken }),
        signal: this.signal,
      });
      if (!response.ok) {
        this.end(outcomes.refused);
        return;
      }
      const lines = (await response.text()).split("\n");
      if (this.isOver()) {
        return;
      }
      // Only the line of the answer crosses: whatever else may come could hold a token.
      const answer = lines.find((line) => line.startsWith(`[["wrb.fr","${listCall}",`));
      if (!answer) {
        this.end(outcomes.refused);
        return;
      }
      this.#voices = answer;
      this.end(outcomes.complete);
    }

    async #readValues() {
      const response = await fetch(appAddress, {
        cache: "no-store",
        credentials: "include",
        signal: this.signal,
      });
      if (!response.ok) {
        this.end(outcomes.refused);
        return;
      }
      const html = await response.text();
      const requestToken = pageValue(html, PageValue.requestToken);
      if (!requestToken) {
        this.end(outcomes.notSignedIn);
        return;
      }
      this.#values = {
        requestToken,
        session: pageValue(html, PageValue.session),
        build: pageValue(html, PageValue.build),
      };
    }
  };
}
