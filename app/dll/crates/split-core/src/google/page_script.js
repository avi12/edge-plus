(PageTask, request) => {
  // Runs in a page of gemini.google.com, in a world of its own. It asks for the voices as Gemini's
  // own picker does, with batched calls in one request, and does nothing else: it never picks a
  // voice, writes a setting or sends a text. The network code adds the cookies; nothing here reads
  // them.
  const listCall = "ehqUIc";
  const callAddress = "/_/BardChatUi/data/batchexecute";
  // The site's app, which holds what its calls have to carry. Our own page is not the app, and our
  // world could not see the app's variables if it were.
  const appAddress = "/app";
  // The names Google gives them. The first is there for a signed-in account only.
  const PageValue = { requestToken: "SNlM0e", session: "FdrFJe", build: "cfb2h", language: "TuX5cc" };
  const { outcomes, languages: pageLanguages } = request;

  const pageValue = (html, name) => {
    const [, text] = html.match(new RegExp(`"${name}":("(?:[^"\\\\]|\\\\.)*")`)) ?? [];
    return text ? JSON.parse(text) : "";
  };

  const languageOf = (tag) => {
    try {
      return new Intl.Locale(tag).language;
    } catch {
      return "";
    }
  };
  // The words that describe a voice are in the language it is listed for. So the list is asked for in
  // Gemini's own language, as its picker does, in those of the pages that were read, and in each
  // other the browser prefers.
  const languagesToAskFor = (geminiLanguage) => {
    const tags = new Map();
    for (const tag of [geminiLanguage, ...pageLanguages, ...navigator.languages]) {
      const language = languageOf(tag);
      if (language && !tags.has(language)) {
        tags.set(language, tag);
      }
    }
    return [...tags.values()];
  };
  // Without this Google leaves two voices out of the list for each language.
  const isEveryVoiceListed = true;
  // Which English a voice speaks, Google says only for America's: there it names the accent of each
  // that has another. Whether it does so for every voice is not known, so that is asked for as well.
  const listsFor = (tag) =>
    languageOf(tag) === "en" ? [["en-US", isEveryVoiceListed], ["en-US"]] : [[tag, isEveryVoiceListed]];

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
      const { session, build, requestToken, language } = this.#values;
      const languages = languagesToAskFor(language);
      const query = new URLSearchParams({
        rpcids: listCall,
        "source-path": appAddress,
        bl: build,
        "f.sid": session,
        hl: languages[0],
        rt: "c",
      });
      const lists = languages.flatMap(listsFor);
      const calls = [lists.map((list, i) => [listCall, JSON.stringify(list), null, `${i + 1}`])];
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
      // Only the lines of the answers cross: whatever else may come could hold a token.
      const answers = lines.filter((line) => line.startsWith(`[["wrb.fr","${listCall}",`));
      if (answers.length === 0) {
        this.end(outcomes.refused);
        return;
      }
      this.#voices = answers.join("\n");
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
        language: pageValue(html, PageValue.language),
      };
    }
  };
}
