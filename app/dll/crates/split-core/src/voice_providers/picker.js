(box, offered, linkNotes, edgeVoiceDetails) => {
  // Runs in Edge's own "Voice options" box of Read Aloud, next to its script: puts a "Provider" list
  // above the voices, which then shows one provider's only; choosing one there puts a voice of it in
  // use. A run takes the place of the one before it; one with nobody offered leaves the box as Edge
  // made it. What it relies on in Edge's page (159.0.4402.78) is in docs/re/read-aloud-voices.md.
  "use strict";
  const { providers, growth, separator } = box;
  const stateName = "edgePlusVoiceProviders";
  const pickerId = "edgePlusVoiceProvider";
  const promptId = "edgePlusVoicePrompt";
  const lastVoicesKey = "edgePlusLastVoices";
  const providerTitle = "Provider";
  const svgNamespace = "http://www.w3.org/2000/svg";
  // As a box opens, Edge has its page show the voice of its own last pick, and the one in use only
  // some 10 ms later.
  const settleMilliseconds = 100;

  const edgesOwn = providers.find(({ isEdgesOwn }) => isEdgesOwn);
  const others = providers.filter((provider) => !provider.isEdgesOwn);
  const listed = providers.filter(({ isEdgesOwn, name }) => isEdgesOwn || offered.includes(name));

  // An added voice's name, an option's value, ends with its provider's invisible tag; every other
  // voice is one Edge lists itself.
  const providerOf = (voice) => others.find(({ tag }) => voice.endsWith(tag)) ?? edgesOwn;

  // The row of an online voice of Edge's reads as an added voice's does, and ends with the language:
  // Edge lists every one.
  const edgesOnlineVoice = /^Microsoft (?<name>.+) Online \(Natural\) - (?<language>.+)$/;
  const detailsOf = new Map(Object.entries(edgeVoiceDetails));
  const labelOf = (voice) => {
    const online = voice.match(edgesOnlineVoice)?.groups;
    return online ? [online.name, detailsOf.get(voice), online.language].filter(Boolean).join(separator) : null;
  };
  // The label alone: Edge saves and compares a pick by the option's value and text.
  const setLabel = (option, label) => {
    if (option.getAttribute("label") === label) {
      return;
    }
    if (label) {
      option.setAttribute("label", label);
    } else {
      option.removeAttribute("label");
    }
  };

  const element = (tag, properties = {}, children = []) => {
    const made = Object.assign(document.createElement(tag), properties);
    made.append(...children);
    return made;
  };

  const logoOf = ({ logo }) => {
    const picture = document.createElementNS(svgNamespace, "svg");
    picture.setAttribute("viewBox", logo.viewBox);
    picture.setAttribute("aria-hidden", "true");
    for (const { fill, path } of logo.shapes) {
      const shape = document.createElementNS(svgNamespace, "path");
      shape.setAttribute("fill", fill);
      shape.setAttribute("d", path);
      picture.append(shape);
    }
    return picture;
  };

  const optionOf = (provider) =>
    element("option", { value: provider.name }, [logoOf(provider), element("span", { textContent: provider.name })]);

  // Tells the DLL whether Edge's link to more voices is in the box, whose height it sets: a preload of
  // a text marked for that, which is never fetched or spoken.
  const tellLink = (isShown) => {
    const note = new SpeechSynthesisUtterance(linkNotes.boxName);
    note.lang = isShown ? linkNotes.shown : linkNotes.hidden;
    speechSynthesis.preload?.(0, [note]);
  };

  // The box's own rules for a `select` apply to ours too; these undo what `base-select` changes, and
  // draw the open list as Edge draws the one of the voices.
  const boxRules = (voicesId) => `
    #${voicesId} option:disabled {
      display: none;
    }
    /* Edge's link to more voices: there it says how to add Microsoft's. */
    .voice-container:not(:has(#${pickerId} option[value="${edgesOwn.name}"]:checked)) .add-more-voice-container {
      display: none;
    }
    .voice-option-container {
      height: auto;
      min-height: 100vh;
    }
    .voice-provider-container {
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: var(--smtc-padding-content-xx-small);
      box-sizing: border-box;
      height: calc(${growth}px - var(--smtc-padding-content-x-small));
    }
    #${pickerId}, #${pickerId}::picker(select) {
      appearance: base-select;
    }
    #${pickerId} {
      box-sizing: border-box;
      justify-content: space-between;
      padding-inline-start: calc(var(--smtc-padding-content-small) + 4px);
      font-size: var(--smtc-text-global-body3-font-size);
      &::picker-icon {
        content: "";
        width: 10px;
        height: 6px;
        background: currentColor;
        clip-path: polygon(0 1px, 1px 0, 50% 4px, calc(100% - 1px) 0, 100% 1px, 50% 100%);
      }
      &::picker(select) {
        width: anchor-size(width);
        box-sizing: border-box;
        margin-block: 2px;
        padding: 0;
        border: 1px solid var(--smtc-stroke-ctrl-on-outline-rest);
        border-radius: var(--smtc-corner-ctrl-sm-rest);
        background: var(--smtc-background-flyout-solid);
      }
      button, selectedcontent, option {
        display: flex;
        align-items: center;
        gap: 8px;
      }
      svg {
        flex: none;
        width: 16px;
        height: 16px;
      }
      option {
        min-height: 28px;
        padding-block: 0;
        padding-inline: calc(var(--smtc-padding-content-small) + 4px);
        border-radius: 0;
        &::checkmark {
          display: none;
        }
        &:checked {
          font-weight: 600;
        }
        &:is(:hover, :focus-visible) {
          outline: none;
          background: color-mix(in srgb, currentColor 18%, var(--smtc-background-flyout-solid));
        }
      }
    }
    @media (forced-colors: active) {
      #${pickerId} {
        &::picker-icon {
          background: ButtonText;
        }
        option:is(:hover, :focus-visible) {
          forced-color-adjust: none;
          background: Highlight;
          color: HighlightText;
        }
      }
    }
  `;

  const install = (pane) => {
    const { shadowRoot } = pane;
    const voices = shadowRoot?.querySelector("select");
    const voicesContainer = voices?.closest(".voice-container");
    if (!voicesContainer) {
      return;
    }
    const leaving = new AbortController();
    const untilLeaving = { signal: leaving.signal };
    let voiceInUse = pane.voiceOptionsPaneState.currentVoiceURI;
    // The voice last in use from each provider, to go back to. The page itself keeps it, since
    // Edge's own pages do not keep what they store (159.0.4402.78: localStorage is empty again
    // seconds after it was written), and the page outlives the bar.
    const lastVoices = (globalThis[lastVoicesKey] ??= {});
    // The provider chosen in the list while no voice of it is in use: it has none to offer.
    let providerBrowsed;
    // What the DLL was last told of Edge's link; undefined when it has to be told again.
    let wasLinkShown;
    let telling;

    const prompt = element("option", {
      id: promptId,
      value: "",
      hidden: true,
      disabled: true,
      textContent: voices.ariaLabel,
    });
    const picker = element("select", { id: pickerId, ariaLabel: providerTitle }, [
      element("button", {}, [element("selectedcontent")]),
      ...listed.map(optionOf),
    ]);
    const container = element("div", { className: "voice-provider-container" }, [
      element("div", { className: "voice-title", textContent: providerTitle }),
      picker,
    ]);

    // Disabled and not only out of sight: a letter typed on the closed list picks any voice that is
    // enabled, displayed or not, and the text would go to a provider nobody chose.
    const offerVoicesOf = (provider) => {
      for (const option of voices.options) {
        option.disabled = option === prompt || providerOf(option.value) !== provider;
      }
    };
    const labelVoices = () => {
      for (const option of voices.options) {
        setLabel(option, labelOf(option.value));
      }
    };
    const noteLink = (isLinkShown) => {
      clearTimeout(telling);
      // A hidden box is told of once it is shown again.
      if (document.hidden || isLinkShown === wasLinkShown) {
        return;
      }
      telling = setTimeout(() => {
        wasLinkShown = isLinkShown;
        tellLink(isLinkShown);
      }, wasLinkShown === undefined ? settleMilliseconds : 0);
    };
    // Sets only what differs: Edge's own changes are watched, and an open list would close.
    const showVoice = () => {
      const inUse = providerOf(voiceInUse);
      if (voiceInUse) {
        lastVoices[inUse.name] = voiceInUse;
      }
      const provider = providerBrowsed ?? inUse;
      picker.value = provider.name;
      noteLink(provider === edgesOwn);
      offerVoicesOf(provider);
      labelVoices();
      // A provider whose voices are not known yet says why the list is empty.
      const hasVoices = [...voices.options].some(({ disabled }) => !disabled);
      const promptText = (!hasVoices && provider.emptyHint) || voices.ariaLabel;
      if (prompt.textContent !== promptText) {
        prompt.textContent = promptText;
      }
      const isVoiceShown = provider === providerOf(voiceInUse);
      const optionInUse = isVoiceShown && [...voices.options].find(({ value }) => value === voiceInUse);
      const shown = optionInUse || prompt;
      if (voices.selectedOptions[0] !== shown) {
        shown.selected = true;
      }
    };
    const showVoiceInUse = () => {
      providerBrowsed = undefined;
      showVoice();
    };
    // Choosing a provider puts a voice of it in use, told to Edge as a pick in its own list: the
    // one last in use from it, else its first. Edge's own list starts with whatever language, so
    // without a last one it waits for a pick.
    const useVoiceOf = (provider) => {
      providerBrowsed = provider;
      showVoice();
      if (provider === providerOf(voiceInUse)) {
        return;
      }
      const offered = [...voices.options].filter(({ disabled }) => !disabled);
      const last = offered.find(({ value }) => value === lastVoices[provider.name]);
      const wanted = last ?? (provider.isEdgesOwn ? undefined : offered[0]);
      if (wanted) {
        wanted.selected = true;
        voices.dispatchEvent(new Event("change", { bubbles: true, composed: true }));
      }
    };

    picker.addEventListener("change", () => useVoiceOf(listed.find(({ name }) => name === picker.value)));
    // Escape anywhere in the box closes the box.
    picker.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && picker.matches(":open")) {
        event.stopPropagation();
      }
    });
    voices.addEventListener("change", () => {
      voiceInUse = voices.value;
      showVoiceInUse();
    }, untilLeaving);
    // Edge keeps the box while it is hidden: shown again, it is on the voice in use, and may have
    // another height.
    document.addEventListener("visibilitychange", () => {
      wasLinkShown = undefined;
      showVoiceInUse();
    }, untilLeaving);

    const stateWatcher = {
      handleChange() {
        const { currentVoiceURI } = pane.voiceOptionsPaneState;
        if (currentVoiceURI !== voiceInUse) {
          providerBrowsed = undefined;
        }
        voiceInUse = currentVoiceURI;
        showVoice();
      },
    };
    pane.$fastController.subscribe(stateWatcher, "voiceOptionsPaneState");
    const optionsWatcher = new MutationObserver(showVoice);
    optionsWatcher.observe(voices, { subtree: true, childList: true, attributeFilter: ["value", "selected"] });

    const styles = new CSSStyleSheet();
    styles.replaceSync(boxRules(voices.id));
    shadowRoot.adoptedStyleSheets.push(styles);
    voices.prepend(prompt);
    voicesContainer.prepend(container);
    showVoice();

    const remove = () => {
      leaving.abort();
      clearTimeout(telling);
      optionsWatcher.disconnect();
      pane.$fastController.unsubscribe(stateWatcher, "voiceOptionsPaneState");
      container.remove();
      prompt.remove();
      for (const option of voices.options) {
        option.disabled = false;
        setLabel(option, null);
      }
      shadowRoot.adoptedStyleSheets = shadowRoot.adoptedStyleSheets.filter((sheet) => sheet !== styles);
      const optionInUse = [...voices.options].find(({ value }) => value === voiceInUse);
      if (optionInUse) {
        optionInUse.selected = true;
      }
      delete globalThis[stateName];
    };
    globalThis[stateName] = { remove };
  };

  globalThis[stateName]?.remove();
  const pane = document.querySelector("voice-options-pane");
  if (pane && offered.length > 0) {
    install(pane);
  }
}
