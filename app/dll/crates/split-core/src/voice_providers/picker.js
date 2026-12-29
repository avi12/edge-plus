(box, offered, accounts, notes, edgeVoiceDetails, outputList) => {
  // Runs in Edge's own "Voice options" box of Read Aloud, next to its script: puts a "Provider" list
  // above the voices, which then shows one provider's only; choosing one there puts a voice of it in
  // use. Under them go buttons for the account that the provider's voices speak through, where Edge's
  // link to more voices is for Microsoft's, and an "Audio output" list of the devices to hear them
  // from. A run takes the place of the one before it; one with nobody offered leaves the box as Edge
  // made it. What it relies on in Edge's page (159.0.4402.78) is in docs/re/read-aloud-voices.md.
  "use strict";
  const { providers, growth, separator, accountButtons, disconnectedHint } = box;
  const stateName = "edgePlusVoiceProviders";
  const pickerId = "edgePlusVoiceProvider";
  const promptId = "edgePlusVoicePrompt";
  const lastVoicesKey = "edgePlusLastVoices";
  const providerTitle = "Provider";
  const outputTitle = "Audio output";
  const addedList = "edge-plus-list";
  const accountRow = "edge-plus-account";
  const AccountAction = {
    signIn: "signIn",
    connect: "connect",
    switchAccount: "switchAccount",
    disconnect: "disconnect",
  };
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

  const drawn = ({ viewBox, shapes }) => {
    const picture = document.createElementNS(svgNamespace, "svg");
    picture.setAttribute("viewBox", viewBox);
    picture.setAttribute("aria-hidden", "true");
    for (const { fill, path } of shapes) {
      const shape = document.createElementNS(svgNamespace, "path");
      shape.setAttribute("fill", fill);
      shape.setAttribute("d", path);
      picture.append(shape);
    }
    return picture;
  };

  const optionOf = (provider) =>
    element("option", { value: provider.name }, [drawn(provider.logo), element("span", { textContent: provider.name })]);

  // A list of ours, with a title as Edge's have one.
  const listOf = (title, properties, options) => {
    const list = element("select", { className: addedList, ariaLabel: title, ...properties }, [
      element("button", {}, [element("selectedcontent")]),
      ...options,
    ]);
    // Escape anywhere in the box closes the box.
    list.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && list.matches(":open")) {
        event.stopPropagation();
      }
    });
    const container = element("div", { className: "edge-plus-list-container" }, [
      element("div", { className: "voice-title", textContent: title }),
      list,
    ]);
    return { list, container };
  };

  // Tells the DLL something: a preload of a text marked for that, which is never fetched or spoken.
  const tell = (mark, text) => {
    const note = new SpeechSynthesisUtterance(text);
    note.lang = mark;
    speechSynthesis.preload?.(0, [note]);
  };

  const isDisconnected = ({ name }) => accounts.disconnected.includes(name);

  // What can be done about the account of a provider. An InPrivate window has none of its own.
  const actionsFor = (provider, hasVoices) => {
    if (!accounts.canChange) {
      return [];
    }
    if (isDisconnected(provider)) {
      return [AccountAction.connect];
    }
    if (!hasVoices) {
      return provider.emptyHint ? [AccountAction.signIn] : [];
    }
    return provider.usesAccount ? [AccountAction.switchAccount, AccountAction.disconnect] : [];
  };

  const makeAccountButtons = (press) => {
    const buttons = accountButtons.map(({ action, label, icon }) => {
      const button = element("button", { type: "button" }, [drawn(icon), element("span", { textContent: label })]);
      button.addEventListener("click", () => press(action));
      return { action, button };
    });
    const container = element("div", { className: accountRow }, buttons.map(({ button }) => button));
    const showActions = (actions) => {
      for (const { action, button } of buttons) {
        button.hidden = !actions.includes(action);
      }
      container.hidden = actions.length === 0;
    };
    return { container, showActions };
  };

  const makeOutputList = (first) => {
    const { list, container } = listOf(outputTitle, {}, []);
    let written;
    const showOutputs = ({ outputs, inUse }) => {
      const wanted = JSON.stringify(outputs);
      // An open list would close.
      if (wanted !== written) {
        written = wanted;
        const options = outputs.map(({ id, name }) =>
          element("option", { value: id, title: name }, [element("span", { textContent: name })]));
        list.replaceChildren(list.firstElementChild, ...options);
      }
      if (list.value !== inUse) {
        list.value = inUse;
      }
    };
    showOutputs(first);
    list.addEventListener("change", () => tell(notes.output, list.value));
    return { container, showOutputs };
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
    /* As high as that link's line. */
    .${accountRow} {
      display: flex;
      align-items: flex-start;
      gap: var(--smtc-padding-content-medium);
      height: 19px;
      &[hidden], button[hidden] {
        display: none;
      }
      button {
        appearance: none;
        display: flex;
        align-items: center;
        gap: 4px;
        padding: 0;
        border: 0;
        border-radius: 2px;
        background: none;
        color: var(--smtc-ctrl-link-foreground-brand-rest, var(--smtc-foreground-ctrl-brand-rest));
        font-family: var(--smtc-text-style-default-regular-font-family);
        font-size: var(--smtc-text-global-caption1-font-size);
        line-height: var(--smtc-text-global-caption1-line-height);
        cursor: pointer;
        &:hover {
          text-decoration: underline;
        }
        &:focus-visible {
          outline: 2px solid currentColor;
          outline-offset: 2px;
        }
      }
      svg {
        flex: none;
        width: 12px;
        height: 12px;
      }
    }
    .edge-plus-list-container {
      display: flex;
      flex-direction: column;
      align-items: flex-start;
      gap: var(--smtc-padding-content-xx-small);
      box-sizing: border-box;
      height: calc(${growth}px - var(--smtc-padding-content-x-small));
    }
    .${addedList}, .${addedList}::picker(select) {
      appearance: base-select;
    }
    .${addedList} {
      box-sizing: border-box;
      justify-content: space-between;
      padding-inline-start: calc(var(--smtc-padding-content-small) + 4px);
      font-size: var(--smtc-text-global-body3-font-size);
      &::picker-icon {
        content: "";
        width: 10px;
        height: 6px;
        flex: none;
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
        scrollbar-width: thin;
        scrollbar-color: color-mix(in srgb, currentColor 50%, transparent) transparent;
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
      /* A name that is too long is cut, not the arrow. */
      button, selectedcontent, span {
        min-width: 0;
      }
      span {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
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
      .${addedList} {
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

  // `providerHeld` is one to stay on whatever voice is in use: its account was just changed here.
  const install = (pane, providerHeld) => {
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
    let providerBrowsed = providerHeld;
    // Whether it stays when Edge puts another voice in use, as it does once the voices are gone.
    let isBrowsedHeld = Boolean(providerHeld);
    // What the DLL was last told of the line under the voices; undefined when it has to be told again.
    let wasLineShown;
    let telling;

    const prompt = element("option", {
      id: promptId,
      value: "",
      hidden: true,
      disabled: true,
      textContent: voices.ariaLabel,
    });
    const { list: picker, container } = listOf(providerTitle, { id: pickerId }, listed.map(optionOf));
    const account = makeAccountButtons((action) => {
      const provider = listed.find(({ name }) => name === picker.value);
      providerBrowsed = provider;
      isBrowsedHeld = true;
      tell(notes[action], provider.name);
    });
    const outputs = outputList && makeOutputList(outputList);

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
    const noteLine = (isLineShown) => {
      clearTimeout(telling);
      // A hidden box is told of once it is shown again.
      if (document.hidden || isLineShown === wasLineShown) {
        return;
      }
      telling = setTimeout(() => {
        wasLineShown = isLineShown;
        tell(isLineShown ? notes.lineShown : notes.lineHidden, notes.boxName);
      }, wasLineShown === undefined ? settleMilliseconds : 0);
    };
    // Sets only what differs: Edge's own changes are watched, and an open list would close.
    const showVoice = () => {
      const inUse = providerOf(voiceInUse);
      if (voiceInUse) {
        lastVoices[inUse.name] = voiceInUse;
      }
      const provider = providerBrowsed ?? inUse;
      picker.value = provider.name;
      offerVoicesOf(provider);
      labelVoices();
      // A provider whose voices are not known yet says why the list is empty.
      const hasVoices = [...voices.options].some(({ disabled }) => !disabled);
      const emptyHint = isDisconnected(provider) ? disconnectedHint : provider.emptyHint;
      const promptText = (!hasVoices && emptyHint) || voices.ariaLabel;
      if (prompt.textContent !== promptText) {
        prompt.textContent = promptText;
      }
      const actions = actionsFor(provider, hasVoices);
      account.showActions(actions);
      noteLine(provider === edgesOwn || actions.length > 0);
      const isVoiceShown = provider === providerOf(voiceInUse);
      const optionInUse = isVoiceShown && [...voices.options].find(({ value }) => value === voiceInUse);
      const shown = optionInUse || prompt;
      if (voices.selectedOptions[0] !== shown) {
        shown.selected = true;
      }
    };
    const showVoiceInUse = () => {
      providerBrowsed = undefined;
      isBrowsedHeld = false;
      showVoice();
    };
    // Choosing a provider puts a voice of it in use, told to Edge as a pick in its own list: the
    // one last in use from it, else its first. Edge's own list starts with whatever language, so
    // without a last one it waits for a pick.
    const useVoiceOf = (provider) => {
      providerBrowsed = provider;
      isBrowsedHeld = false;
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
    voices.addEventListener("change", () => {
      voiceInUse = voices.value;
      showVoiceInUse();
    }, untilLeaving);
    // Edge keeps the box while it is hidden: shown again, it is on the voice in use, and may have
    // another height.
    document.addEventListener("visibilitychange", () => {
      wasLineShown = undefined;
      showVoiceInUse();
    }, untilLeaving);

    const stateWatcher = {
      handleChange() {
        const { currentVoiceURI } = pane.voiceOptionsPaneState;
        if (currentVoiceURI !== voiceInUse && !isBrowsedHeld) {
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
    voicesContainer.append(account.container);
    if (outputs) {
      voicesContainer.append(outputs.container);
    }
    showVoice();

    // Gives the name of the provider to stay on, for the run that takes this one's place.
    const remove = () => {
      leaving.abort();
      clearTimeout(telling);
      optionsWatcher.disconnect();
      pane.$fastController.unsubscribe(stateWatcher, "voiceOptionsPaneState");
      container.remove();
      account.container.remove();
      outputs?.container.remove();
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
      return isBrowsedHeld ? providerBrowsed.name : undefined;
    };
    globalThis[stateName] = { remove, showOutputs: outputs?.showOutputs };
  };

  const heldName = globalThis[stateName]?.remove();
  const pane = document.querySelector("voice-options-pane");
  if (pane && offered.length > 0) {
    install(pane, listed.find(({ name }) => name === heldName));
  }
}
