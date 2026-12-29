(PageTask, request) => {
  // Runs in a page of claude.ai, in a world of its own. It asks the service behind the page's Read
  // aloud button for one text, or for the voices that Claude's apps are told of. The network code
  // adds the cookies; nothing here reads them.
  const CloseCode = { normal: 1000, unknownBackend: 4421 };
  const signedOutStatuses = [401, 403];
  const { outcomes } = request;
  // One of the settings that the server hands each of Claude's apps as it starts: by language, the
  // voices it offers. It names a setting by the hash of its name alone.
  const voicesSetting = "mobile_deedee_config";
  const hashOf = (name) => {
    const add = (hash, character) => (Math.imul(hash, 31) + character.charCodeAt(0)) | 0;
    return `${[...name].reduce(add, 0) >>> 0}`;
  };
  // A setting's value is that of its first rule that has one, else its default.
  const valueOf = ({ rules = [], defaultValue } = {}) => {
    const rule = rules.find((candidate) => "force" in candidate);
    return rule ? rule.force : defaultValue;
  };
  const textOrNull = (value) => (typeof value === "string" ? value : null);

  return class Task extends PageTask {
    #packets = [];
    #voices = null;
    #hasBegun = false;
    #isTextSent = false;
    #hasSound = false;
    #socket = null;

    takeNews() {
      const news = { sound: this.#packets, voices: this.#voices };
      this.#packets = [];
      this.#voices = null;
      return news;
    }

    // The next drain goes on once the socket is open: it shows that the text is still wanted.
    async takeStep() {
      if (!this.#hasBegun) {
        this.#hasBegun = true;
        const organization = await this.#findOrganization();
        if (!organization || this.isOver()) {
          return;
        }
        if (request.text === null) {
          await this.#readVoices(organization);
        } else {
          this.#connect(organization, true);
        }
        return;
      }
      const canSend = this.#socket?.readyState === WebSocket.OPEN && !this.#isTextSent;
      if (canSend) {
        this.#isTextSent = true;
        this.#socket.send(JSON.stringify({ type: "text_chunk", text: request.text }));
        this.#socket.send(JSON.stringify({ type: "close_stream" }));
      }
    }

    // An account can hold an organization for the API beside the one that chats. With several that
    // chat, only a cookie says which one the user has selected, and those are not read here: a
    // private page must not go out under an employer's account by a guess.
    async #findOrganization() {
      const organizations = await this.#fetchJson("/api/organizations");
      if (!organizations) {
        return null;
      }
      const chatting = organizations.filter(({ capabilities }) => capabilities?.includes("chat"));
      if (chatting.length !== 1) {
        this.end(chatting.length === 0 ? outcomes.refused : outcomes.severalOrganizations);
        return null;
      }
      return chatting[0].uuid;
    }

    // What an address of the site answers; null, and the end, when it doesn't.
    async #fetchJson(address) {
      const response = await fetch(address, { credentials: "include", signal: this.signal });
      if (response.ok) {
        return response.json();
      }
      const isChallenge = response.headers.has("cf-mitigated");
      const isSignedOut = signedOutStatuses.includes(response.status) && !isChallenge;
      this.end(isSignedOut ? outcomes.notSignedIn : outcomes.refused);
      return null;
    }

    // The answer tells of the account too. Only the voices leave the page.
    async #readVoices(organization) {
      const query = new URLSearchParams({
        statsig_hashing_algorithm: "djb2",
        growthbook_format: "sdk",
        include_system_prompts: "false",
      });
      const start = await this.#fetchJson(`/edge-api/bootstrap/${organization}/app_start?${query}`);
      if (!start || this.isOver()) {
        return;
      }
      const setting = valueOf(start.growthbook?.features?.[hashOf(voicesSetting)]);
      const languages = setting?.speech_input?.supported_languages;
      if (!Array.isArray(languages)) {
        this.end(outcomes.refused);
        return;
      }
      this.#voices = languages.map(({ code, voices }) => ({
        code: textOrNull(code),
        voices: (voices ?? []).map(({ id, display_name: name, gender }) => ({
          id: textOrNull(id),
          name: textOrNull(name),
          gender: textOrNull(gender),
        })),
      }));
      this.end(outcomes.complete);
    }

    #connect(organization, isBackendNamed) {
      const url = new URL("/api/ws/text_to_speech/text_stream", request.origin);
      url.protocol = url.protocol.replace("http", "ws");
      url.search = new URLSearchParams({
        output_format: "opus_48000_32",
        voice: request.voice,
        tts_speed: "1.00",
        client_platform: "web_claude_ai",
        ...(isBackendNamed && { speech_backend: "claudeai-speech" }),
        organization_uuid: organization,
      });
      const socket = new WebSocket(url.href);
      this.#socket = socket;
      this.signal.addEventListener("abort", () => socket.close());
      socket.binaryType = "arraybuffer";
      socket.onmessage = ({ data }) => {
        if (this.isOver()) {
          return;
        }
        if (typeof data === "string") {
          this.#readMessage(JSON.parse(data));
          return;
        }
        this.#hasSound = true;
        this.#packets.push(btoa(String.fromCharCode(...new Uint8Array(data))));
      };
      socket.onclose = ({ code }) => {
        if (this.isOver()) {
          return;
        }
        // The page itself then asks again without naming the backend.
        if (code === CloseCode.unknownBackend && isBackendNamed && !this.#hasSound) {
          this.#isTextSent = false;
          this.#connect(organization, false);
          return;
        }
        const isLost = this.#hasSound || code === CloseCode.normal;
        this.end(isLost ? outcomes.closed : outcomes.refused);
      };
    }

    #readMessage(message) {
      switch (message.type) {
        case "SpeechComplete":
          this.end(outcomes.complete);
          break;
        case "SpeechError":
          this.end((message.limit ?? null) === null ? outcomes.refused : outcomes.limitReached);
          break;
        case "error":
          this.end(
            message.error?.type === "rate_limit_error" ? outcomes.limitReached : outcomes.refused,
          );
          break;
      }
    }
  };
}
