(PageTask, request, shared) => {
  // Runs in a page of chatgpt.com, in a world of its own. It asks the service behind the page's Read
  // aloud button for one text, or for the list of its voices. The network code adds the cookies;
  // nothing here reads them.
  const Status = { badRequest: 400, signedOut: 401, unprocessable: 422, limitReached: 429 };
  const fieldRefusals = [Status.badRequest, Status.unprocessable];
  const { outcomes } = request;
  // The user may sign in as somebody else meanwhile, and a text must not go out under the old account.
  const longestTokenUse = 60_000;
  const modelHeader = "OAI-Read-Aloud-Model";
  const knownModels = ["legacy", "latest"];
  // The site's own pages are HTML with the access token in them, so nothing but sound is passed on.
  const soundTypes = ["audio/", "application/octet-stream"];

  // An ID3 tag, or the sync bits that start an MPEG audio frame.
  const looksLikeMp3 = ([first, second, third] = []) =>
    (first === 0x49 && second === 0x44 && third === 0x33) ||
    (first === 0xff && (second & 0xe0) === 0xe0);

  const outcomeOf = ({ status, headers }) => {
    if (headers.has("cf-mitigated")) {
      return outcomes.challenged;
    }
    switch (status) {
      case Status.signedOut:
        return outcomes.notSignedIn;
      case Status.limitReached:
        return outcomes.limitReached;
      default:
        return outcomes.refused;
    }
  };

  // The sign-in. The token stays in here: it has no way out but the header of a request to the site.
  class Session {
    #token = null;
    #readAt = 0;
    #model = null;
    #canNameVoice = true;

    hasToken() {
      return this.#token !== null && performance.now() - this.#readAt < longestTokenUse;
    }

    forgetToken() {
      this.#token = null;
    }

    // Gives the outcome when there is no token to be had, else null.
    async readToken(signal) {
      this.forgetToken();
      const response = await fetch("/api/auth/session", {
        cache: "no-store",
        credentials: "include",
        redirect: "error",
        signal,
      });
      if (!response.ok) {
        return outcomeOf(response);
      }
      const { accessToken } = (await response.json()) ?? {};
      const isSignedIn = typeof accessToken === "string" && accessToken !== "";
      if (!isSignedIn) {
        return outcomes.notSignedIn;
      }
      this.#token = accessToken;
      this.#readAt = performance.now();
      return null;
    }

    fetchVoices(signal) {
      return this.#fetch("/backend-api/settings/voices", { signal });
    }

    // Whether the voice was named, and now no longer is.
    stopNamingVoice() {
      const wasNamed = this.#canNameVoice;
      this.#canNameVoice = false;
      return wasNamed;
    }

    // The site names no voice: the service takes the one set in the account. It doesn't heed one in
    // the address (heard), and whether it heeds one beside the text is unknown.
    async fetchSpeech({ text, voice }, signal) {
      const isVoiceNamed = this.#canNameVoice && voice !== null;
      const response = await this.#fetch("/backend-api/read-aloud/synthesize?format=mp3", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...(this.#model && { [modelHeader]: this.#model }),
        },
        body: JSON.stringify({ text, ...(isVoiceNamed && { voice }) }),
        signal,
      });
      // The first answer says it, and the later pieces ask for the same, as the site's do.
      if (response.ok) {
        const model = response.headers.get(modelHeader);
        this.#model ??= knownModels.includes(model) ? model : null;
      } else {
        this.#model = null;
      }
      return response;
    }

    #fetch(address, { headers, ...options }) {
      return fetch(address, {
        ...options,
        credentials: "include",
        headers: { ...headers, Authorization: `Bearer ${this.#token}` },
        redirect: "error",
      });
    }
  }

  const textOrNull = (value) => (typeof value === "string" ? value : null);

  // Kept from one request to the next, so that the token is looked up once.
  const session = (shared.session ??= new Session());

  return class Task extends PageTask {
    #sound = [];
    #voices = null;
    #hasRenewedToken = false;

    takeNews() {
      const news = { sound: this.#sound, voices: this.#voices };
      this.#sound = [];
      this.#voices = null;
      return news;
    }

    async takeStep() {
      // The next drain goes on from here: it shows that the text is still wanted.
      if (!session.hasToken()) {
        const outcome = await session.readToken(this.signal);
        if (outcome) {
          this.end(outcome);
        }
        return;
      }
      const isForVoices = request.text === null;
      const response = await (isForVoices
        ? session.fetchVoices(this.signal)
        : session.fetchSpeech(request, this.signal));
      if (this.isOver()) {
        return;
      }
      const isTokenOld = response.status === Status.signedOut && !this.#hasRenewedToken;
      if (isTokenOld) {
        this.#hasRenewedToken = true;
        session.forgetToken();
        return;
      }
      // A service that takes no such field still reads, in the account's voice.
      const isFieldRefused = !isForVoices && fieldRefusals.includes(response.status);
      if (isFieldRefused && session.stopNamingVoice()) {
        return;
      }
      if (!response.ok) {
        this.end(outcomeOf(response));
        return;
      }
      await (isForVoices ? this.#readVoices(response) : this.#readSound(response));
    }

    async #readVoices(response) {
      const { selected, voices } = await response.json();
      this.#voices = {
        selected: textOrNull(selected),
        voices: voices.map(({ voice, name, description, accent, gender }) => ({
          id: textOrNull(voice),
          name: textOrNull(name),
          description: textOrNull(description),
          accent: textOrNull(accent),
          gender: textOrNull(gender),
        })),
      };
      this.end(outcomes.complete);
    }

    async #readSound(response) {
      const contentType = response.headers.get("Content-Type") ?? "";
      if (!soundTypes.some((type) => contentType.startsWith(type))) {
        this.end(outcomes.refused);
        return;
      }
      const reader = response.body.getReader();
      let hasSound = false;
      while (!this.isOver()) {
        const { done, value } = await reader.read();
        if (done) {
          this.end(hasSound ? outcomes.complete : outcomes.closed);
        } else if (!this.isOver()) {
          // Whatever the answer calls itself, only what begins like MP3 crosses.
          if (!hasSound && !looksLikeMp3(value)) {
            this.end(outcomes.refused);
            return;
          }
          hasSound = true;
          this.#sound.push(value.toBase64());
        }
      }
    }
  };
}
