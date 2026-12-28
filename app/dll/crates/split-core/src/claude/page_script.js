(PageTask, request) => {
  // Runs in a page of claude.ai, in a world of its own. It asks the service behind the page's Read
  // aloud button for one text. The network code adds the cookies; nothing here reads them.
  const CloseCode = { normal: 1000, unknownBackend: 4421 };
  const signedOutStatuses = [401, 403];
  const { outcomes } = request;

  return class Speech extends PageTask {
    #packets = [];
    #hasBegun = false;
    #isTextSent = false;
    #hasSound = false;
    #socket = null;

    takeNews() {
      const sound = this.#packets;
      this.#packets = [];
      return { sound };
    }

    // The next drain goes on once the socket is open: it shows that the text is still wanted.
    async takeStep() {
      if (!this.#hasBegun) {
        this.#hasBegun = true;
        const organization = await this.#findOrganization();
        if (organization && !this.isOver()) {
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
      const response = await fetch("/api/organizations", {
        credentials: "include",
        signal: this.signal,
      });
      if (!response.ok) {
        const isChallenge = response.headers.has("cf-mitigated");
        const isSignedOut = signedOutStatuses.includes(response.status) && !isChallenge;
        this.end(isSignedOut ? outcomes.notSignedIn : outcomes.refused);
        return null;
      }
      const organizations = await response.json();
      const chatting = organizations.filter(({ capabilities }) => capabilities?.includes("chat"));
      if (chatting.length !== 1) {
        this.end(chatting.length === 0 ? outcomes.refused : outcomes.severalOrganizations);
        return null;
      }
      return chatting[0].uuid;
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
