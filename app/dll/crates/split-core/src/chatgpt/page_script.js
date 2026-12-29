(PageTask, request, shared) => {
  // Runs in a page of chatgpt.com, in a world of its own. It asks the service behind the page's Read
  // aloud button for one text, or for the list of its voices. The network code adds the cookies;
  // nothing here reads them.
  const Status = { signedOut: 401, limitReached: 429 };
  const { outcomes } = request;
  // The user may sign in as somebody else meanwhile, and a text must not go out under the old account.
  const longestTokenUse = 60_000;
  const longestVoiceChange = 5_000;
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
    #accountId = null;
    #model = null;
    // The voice this page set in the account. It is set again with each new token: meanwhile the user
    // may have picked another one in ChatGPT.
    #voice = null;
    #lastVoiceChange = Promise.resolve();

    hasToken() {
      return this.#token !== null && performance.now() - this.#readAt < longestTokenUse;
    }

    forgetToken() {
      this.#token = null;
      this.#voice = null;
    }

    speaksIn(voice) {
      return this.#voice === voice;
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
      const { accessToken, account } = (await response.json()) ?? {};
      const isSignedIn = typeof accessToken === "string" && accessToken !== "";
      if (!isSignedIn) {
        return outcomes.notSignedIn;
      }
      this.#token = accessToken;
      this.#accountId = textOrNull(account?.id);
      this.#readAt = performance.now();
      return null;
    }

    fetchVoices(signal) {
      return this.#fetch("/backend-api/settings/voices", { signal });
    }

    // As the site's own voice settings do. The service reads every text in the voice of the account:
    // it heeds none in the address of a text (heard), and the site names none. A change that is given
    // up could still reach the service after the next one, so each waits for the one before, and none
    // is aborted with its task once it was sent.
    setVoice(voice, signal) {
      const change = this.#lastVoiceChange.then(() => {
        signal.throwIfAborted();
        return this.#changeVoice(voice);
      });
      this.#lastVoiceChange = change.catch(() => {});
      return change;
    }

    async #changeVoice(voice) {
      this.#voice = null;
      const setting = new URLSearchParams({ feature: "voice_name", value: voice });
      const response = await this.#fetch(`/backend-api/settings/account_user_setting?${setting}`, {
        method: "PATCH",
        headers: this.#accountId ? { "ChatGPT-Account-ID": this.#accountId } : {},
        signal: AbortSignal.timeout(longestVoiceChange),
      });
      if (response.ok) {
        this.#voice = voice;
      }
      return response;
    }

    async fetchSpeech(text, signal) {
      const response = await this.#fetch("/backend-api/read-aloud/synthesize?format=mp3", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          ...(this.#model && { [modelHeader]: this.#model }),
        },
        body: JSON.stringify({ text }),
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
      const { fetchAnswer, readAnswer } = this.#nextStep();
      const response = await fetchAnswer();
      if (this.isOver()) {
        return;
      }
      const isTokenOld = response.status === Status.signedOut && !this.#hasRenewedToken;
      if (isTokenOld) {
        this.#hasRenewedToken = true;
        session.forgetToken();
        return;
      }
      // Also when the voice can't be set: a text is never read in another one than was picked.
      if (!response.ok) {
        this.end(outcomeOf(response));
        return;
      }
      await readAnswer(response);
    }

    #nextStep() {
      const { text, voice } = request;
      if (text === null) {
        return {
          fetchAnswer: () => session.fetchVoices(this.signal),
          readAnswer: (response) => this.#readVoices(response),
        };
      }
      if (!session.speaksIn(voice)) {
        return {
          fetchAnswer: () => session.setVoice(voice, this.signal),
          // The next drain asks for the text.
          readAnswer: () => {},
        };
      }
      return {
        fetchAnswer: () => session.fetchSpeech(text, this.signal),
        readAnswer: (response) => this.#readSound(response),
      };
    }

    async #readVoices(response) {
      const { voices } = await response.json();
      this.#voices = {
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
