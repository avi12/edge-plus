(makeLanguageField, box, shown, accounts, notes) => {
  // Runs in Edge's own "Voice options" box of Read Aloud, next to its script. Each of these is there
  // if it was asked for, and works without the others:
  // - A "Provider" list above the voices, while a service is offered. The voices are then one
  //   provider's only, and choosing one there puts a voice of it in use. Under them, where Edge's link
  //   to more voices is for Microsoft's, goes a button to connect one that nobody is signed in to (a
  //   link to more voices, if a visitor has some), or who is.
  // - A "Language" field right above the voices (language_field.js), which are then those of that
  //   language: for a provider whose voices are each of one, and for Microsoft with `hasEdgesLanguages`.
  // - An "Audio output" list under it all, of the devices to hear the voices from. Alone, it leaves
  //   the voices as Edge lists them.
  // A run takes the place of the one before it; one with none of them leaves the box as Edge made it.
  // What it relies on in Edge's page (159.0.4402.78) is in docs/re/read-aloud-voices.md.
  "use strict";
  const { providers, growth, styles, separator, connectButton, accountRow, noVoicesHint } = box;
  const { offered, hasEdgesLanguages, edgeVoiceDetails, outputs: outputList } = shown;
  const stateName = "edgePlusVoiceProviders";
  const promptId = "edgePlusVoicePrompt";
  const lastVoicesKey = "edgePlusLastVoices";
  const providerTitle = "Provider";
  const languageTitle = "Language";
  const outputTitle = "Audio output";
  const addedList = "edge-plus-list";
  const connectRow = "edge-plus-connect";
  const accountRowClass = "edge-plus-account";
  const addedProviderClass = "edge-plus-added-provider";
  const svgNamespace = "http://www.w3.org/2000/svg";
  // As a box opens, Edge has its page show the voice of its own last pick, and the one in use only
  // some 10 ms later.
  const settleMilliseconds = 100;

  const edgesOwn = providers.find(({ isEdgesOwn }) => isEdgesOwn);
  const others = providers.filter((provider) => !provider.isEdgesOwn);
  const listed = providers.filter(({ isEdgesOwn, name }) => isEdgesOwn || offered.includes(name));
  const hasProviderList = offered.length > 0;
  const isSortingVoices = hasProviderList || hasEdgesLanguages;

  // An added voice's name, an option's value, ends with its provider's invisible tag; every other
  // voice is one Edge lists itself.
  const providerOf = (voice) => others.find(({ tag }) => voice.endsWith(tag)) ?? edgesOwn;

  const isListedByLanguage = (provider) => provider.isEdgesOwn ? hasEdgesLanguages : provider.hasLanguageList;

  // An added voice that is picked by its language has that at the end of its name, in the language of
  // Edge itself (reader_prelude.h), so Microsoft's are named in it too.
  const partsOf = (voice) => voice.slice(0, -providerOf(voice).tag.length).split(separator);
  const languageNames = new Intl.DisplayNames(undefined, { type: "language", languageDisplay: "standard" });
  // `Intl` throws at what is no language, and an extension's voice may have anything there, or nothing.
  const languageCode = /^(?!und)[a-z]{2,3}(?![a-z])/i;
  const baseLanguageOf = (lang) => {
    const [code] = lang.match(languageCode) ?? [];
    return code ? languageNames.of(code) : "Other";
  };

  // The row of an online voice of Edge's reads as an added voice's does, and ends with the language:
  // Edge lists every one. Under its language's name in the field, a voice needs no more of that than
  // its place, which stands in brackets: "English (United States)".
  const edgesOnlineVoice = /^Microsoft (?<name>.+) Online \(Natural\) - (?<language>.+)$/;
  const windowsVoice = /^(?<name>Microsoft .+) - (?<language>.+)$/;
  const placeIn = (language) => language.match(/\((?<place>.+)\)$/)?.groups.place;
  let detailsOf = new Map(Object.entries(edgeVoiceDetails));
  const labelOf = (voice) => {
    const provider = providerOf(voice);
    if (!provider.isEdgesOwn) {
      return provider.hasLanguageList ? partsOf(voice).slice(0, -1).join(separator) : null;
    }
    const worded = voice.match(edgesOnlineVoice) ?? (hasEdgesLanguages ? voice.match(windowsVoice) : null);
    if (!worded) {
      return null;
    }
    const { name, language } = worded.groups;
    const ending = hasEdgesLanguages ? placeIn(language) : language;
    return [name, detailsOf.get(voice), ending].filter(Boolean).join(separator);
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
    element("option", { value: provider.name, className: provider.isEdgesOwn ? "" : addedProviderClass }, [
      drawn(provider.logo),
      element("span", { textContent: provider.name }),
    ]);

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

  // Where a visitor has voices too, it reads as Edge's link to more voices does.
  const makeConnectButton = (press) => {
    const button = element("button", { type: "button" });
    button.addEventListener("click", press);
    const container = element("div", { className: connectRow, hidden: true }, [button]);
    const showConnect = ({ addVoicesLabel }, canConnect) => {
      container.hidden = !canConnect;
      const label = addVoicesLabel ?? connectButton.label;
      if (button.textContent !== label) {
        const icons = addVoicesLabel ? [] : [drawn(connectButton.icon)];
        button.replaceChildren(...icons, element("span", { textContent: label }));
      }
    };
    return { container, showConnect };
  };

  // Who is signed in: the picture, or the initials until it is there or where there is none, and a button
  // to sign in as somebody else. Empty while the service is being asked.
  const makeAccountRow = (press) => {
    const container = element("div", { className: accountRowClass, hidden: true });
    let written;
    const pictureOf = ({ picture, initials }) => {
      const badge = element("span", { className: "edge-plus-picture", ariaHidden: "true", textContent: initials });
      if (picture) {
        const image = element("img", { src: picture, alt: "" });
        image.addEventListener("error", () => badge.replaceChildren(initials));
        badge.replaceChildren(image);
      }
      return badge;
    };
    const makeSwitchButton = () => {
      const button = element("button", { type: "button", textContent: accountRow.switchAccount });
      button.addEventListener("click", press);
      return button;
    };
    const showAccount = (account, canSwitch) => {
      container.hidden = account === undefined;
      const wanted = JSON.stringify([account, canSwitch]);
      // The button would lose the focus.
      if (wanted === written) {
        return;
      }
      written = wanted;
      if (!account) {
        container.replaceChildren();
        return;
      }
      const { name } = account;
      const text = name ? `${accountRow.signedInAs} ${name}` : accountRow.signedIn;
      container.replaceChildren(
        ...(account.picture || account.initials ? [pictureOf(account)] : []),
        element("div", {}, [
          element("span", { textContent: text, title: name ?? "" }),
          ...(canSwitch ? [makeSwitchButton()] : []),
        ]),
      );
    };
    return { container, showAccount };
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

  // `providerBrowsed` is the one chosen in the list while no voice of it is in use: it has none to
  // offer.
  const install = (pane, providerBrowsed) => {
    const { shadowRoot } = pane;
    const voices = shadowRoot?.querySelector("select");
    const voicesContainer = voices?.closest(".voice-container");
    if (!voicesContainer) {
      return;
    }
    const leaving = new AbortController();
    const untilLeaving = { signal: leaving.signal };
    let voiceInUse;
    // What Edge says each voice speaks: for an added one it is the page's language.
    let edgesLocales;
    let edgesLanguages;
    const readState = () => {
      const { currentVoiceURI, supportedVoices } = pane.voiceOptionsPaneState;
      voiceInUse = currentVoiceURI;
      if (hasEdgesLanguages) {
        edgesLocales = new Map(supportedVoices.map(({ uri, lang }) => [uri, lang]));
        edgesLanguages = new Map(supportedVoices.map(({ uri, lang }) => [uri, baseLanguageOf(lang)]));
      }
    };
    readState();
    // The one the user last picked a voice from.
    let providerPicked;
    // The voice last in use from each provider, to go back to. The page itself keeps it, since
    // Edge's own pages do not keep what they store (159.0.4402.78: localStorage is empty again
    // seconds after it was written), and the page outlives the bar.
    const lastVoices = (globalThis[lastVoicesKey] ??= {});
    // What the DLL was last told of the box; undefined when it has to be told again.
    let toldLayout;
    let telling;

    const prompt = element("option", {
      id: promptId,
      value: "",
      hidden: true,
      disabled: true,
      textContent: voices.ariaLabel,
    });
    const { list: picker, container } = listOf(providerTitle, {}, listed.map(optionOf));
    const connect = makeConnectButton(() => tell(notes.connect, picker.value));
    const account = makeAccountRow(() => tell(notes.switchAccount, picker.value));
    const outputs = outputList && makeOutputList(outputList);
    const languageField = makeLanguageField(element, languageTitle, (language) => useLanguage(language));

    const languageOf = (voice) =>
      providerOf(voice).isEdgesOwn ? edgesLanguages.get(voice) ?? baseLanguageOf("") : partsOf(voice).at(-1);
    const isSignedOut = ({ name }) => accounts.signedOut.includes(name);
    // Where a visitor has none, none of one that nobody is signed in to: a reader that is open may still
    // list them.
    const hasVoicesNow = (provider) => Boolean(provider.addVoicesLabel) || !isSignedOut(provider);
    const optionsOf = (provider) =>
      [...voices.options].filter((option) =>
        option !== prompt && providerOf(option.value) === provider && hasVoicesNow(provider));
    // Disabled and not only out of sight: a letter typed on the closed list picks any voice that is
    // enabled, displayed or not, and the text would go to a provider nobody chose.
    const offerOnly = (offeredOptions) => {
      for (const option of voices.options) {
        option.disabled = !offeredOptions.includes(option);
      }
    };
    // Those of `options` to pick from: of the language of the voice in use, or else of the first one,
    // which is one for the page. Microsoft's list starts with whatever language: there the page's is
    // what Edge says of the voice in use, whoever's it is.
    const showLanguageOf = (provider, options) => {
      if (!isListedByLanguage(provider) || options.length === 0) {
        languageField.show([], "");
        return options;
      }
      const isOfPage = ({ value }) => provider.isEdgesOwn && languageOf(value) === edgesLanguages.get(voiceInUse);
      const { value } = options.find((option) => option.value === voiceInUse) ?? options.find(isOfPage) ?? options[0];
      const language = languageOf(value);
      const languages = new Set(options.map((option) => languageOf(option.value)));
      languageField.show([...languages].sort((first, second) => first.localeCompare(second)), language);
      return options.filter((option) => languageOf(option.value) === language);
    };
    const labelVoices = () => {
      for (const option of voices.options) {
        setLabel(option, labelOf(option.value));
      }
    };
    // The height of the box follows from it.
    const tellLayout = (underVoices) => {
      clearTimeout(telling);
      const layout = JSON.stringify({
        boxName: notes.boxName,
        hasProviderList,
        hasLanguageList: !languageField.container.hidden,
        hasOutputList: Boolean(outputs),
        underVoices,
      });
      // A hidden box is told of once it is shown again.
      if (document.hidden || layout === toldLayout) {
        return;
      }
      telling = setTimeout(() => {
        toldLayout = layout;
        tell(notes.layout, layout);
      }, toldLayout === undefined ? settleMilliseconds : 0);
    };
    // A provider without voices says why the list is empty.
    const promptFor = (provider, hasVoices) => {
      if (hasVoices || provider === edgesOwn) {
        return voices.ariaLabel;
      }
      return isSignedOut(provider) ? provider.signedOutHint : noVoicesHint;
    };
    // The one to show. A sign-in that ended takes the picked voice away, and Microsoft's that reads
    // on then was picked by nobody.
    const providerWanted = () => {
      const isListed = ({ value }) => value === lastVoices[providerPicked.name];
      const hasLostVoice = providerPicked && isSignedOut(providerPicked) && !optionsOf(providerPicked).some(isListed);
      return providerBrowsed ?? (hasLostVoice ? providerPicked : providerOf(voiceInUse));
    };
    // The voice of a service that was just switched off is in use until Edge takes another.
    const providerInView = () => {
      const wanted = providerWanted();
      return listed.includes(wanted) ? wanted : edgesOwn;
    };
    // Only one that differs: Edge's own changes are watched, and an open list would close.
    const select = (option) => {
      if (voices.selectedOptions[0] !== option) {
        option.selected = true;
      }
    };
    const lastVoiceKey = (provider, language) => [provider.name, language].join(separator);
    const rememberVoiceInUse = () => {
      const provider = providerOf(voiceInUse);
      lastVoices[provider.name] = voiceInUse;
      if (isListedByLanguage(provider)) {
        lastVoices[lastVoiceKey(provider, languageOf(voiceInUse))] = voiceInUse;
      }
    };
    // One of the kinds that the DLL knows (box_layout.rs).
    const showUnderVoices = (provider) => {
      const { canConnect, signedIn } = accounts;
      const accountShown = isSignedOut(provider) ? undefined : signedIn[provider.name];
      account.showAccount(accountShown, canConnect);
      const canConnectProvider = isSignedOut(provider) && canConnect;
      connect.showConnect(provider, canConnectProvider);
      if (accountShown !== undefined) {
        return "account";
      }
      return provider === edgesOwn || canConnectProvider ? "link" : "nothing";
    };
    const showVoice = () => {
      if (!isSortingVoices) {
        tellLayout("link");
        return;
      }
      if (voiceInUse) {
        rememberVoiceInUse();
      }
      const provider = providerInView();
      picker.value = provider.name;
      const options = optionsOf(provider);
      const hasVoices = options.length > 0;
      offerOnly(showLanguageOf(provider, options));
      labelVoices();
      const promptText = promptFor(provider, hasVoices);
      if (prompt.textContent !== promptText) {
        prompt.textContent = promptText;
      }
      tellLayout(showUnderVoices(provider));
      select(options.find(({ value }) => value === voiceInUse) ?? prompt);
    };
    const showVoiceInUse = () => {
      providerBrowsed = undefined;
      showVoice();
    };
    // Told to Edge as a pick in its own list.
    const use = (option) => {
      option.disabled = false;
      option.selected = true;
      voices.dispatchEvent(new Event("change", { bubbles: true, composed: true }));
    };
    // The voice of a language to put in use: the one last in use of it, else its first. Of Microsoft's
    // the online ones go before those of Windows, and one of the user's own country before the others.
    const voiceOfLanguage = (provider, language) => {
      const ofLanguage = optionsOf(provider).filter(({ value }) => languageOf(value) === language);
      const last = ofLanguage.find(({ value }) => value === lastVoices[lastVoiceKey(provider, language)]);
      const online = ofLanguage.filter(({ value }) => edgesOnlineVoice.test(value));
      const isOfUsersCountry = ({ value }) => navigator.languages.includes(edgesLocales.get(value));
      return last ?? online.find(isOfUsersCountry) ?? online[0] ?? ofLanguage[0];
    };
    // The voice of a provider to put in use: one for the language of the page where they are listed by
    // it, else the one last in use, else the first. The first of a service is one for the page, and
    // Edge says the page's language of a service's voice in use. Microsoft's list starts with whatever
    // language, so with no last one, or none for the page, it waits for a pick.
    const voiceOf = (provider) => {
      const options = optionsOf(provider);
      if (isListedByLanguage(provider) && options.length > 0) {
        const language = provider.isEdgesOwn ? edgesLanguages.get(voiceInUse) : languageOf(options[0].value);
        return voiceOfLanguage(provider, language);
      }
      const last = options.find(({ value }) => value === lastVoices[provider.name]);
      return last ?? (provider.isEdgesOwn ? undefined : options[0]);
    };
    const useVoiceOf = (provider) => {
      providerBrowsed = provider;
      showVoice();
      if (provider === providerOf(voiceInUse)) {
        return;
      }
      const wanted = voiceOf(provider);
      if (wanted) {
        use(wanted);
      }
    };
    const useLanguage = (language) => {
      const wanted = voiceOfLanguage(providerInView(), language);
      if (wanted && wanted.value !== voiceInUse) {
        use(wanted);
      }
    };

    picker.addEventListener("change", () => useVoiceOf(listed.find(({ name }) => name === picker.value)));
    voices.addEventListener("change", () => {
      voiceInUse = voices.value;
      providerPicked = providerOf(voiceInUse);
      showVoiceInUse();
    }, untilLeaving);
    // Edge keeps the box while it is hidden: shown again, it is on the voice in use, and may have
    // another height.
    document.addEventListener("visibilitychange", () => {
      toldLayout = undefined;
      showVoiceInUse();
    }, untilLeaving);

    const stateWatcher = {
      handleChange() {
        readState();
        showVoice();
      },
    };
    pane.$fastController.subscribe(stateWatcher, "voiceOptionsPaneState");
    const optionsWatcher = new MutationObserver(showVoice);
    optionsWatcher.observe(voices, { subtree: true, childList: true, attributeFilter: ["value", "selected"] });

    const styleSheet = new CSSStyleSheet();
    styleSheet.replaceSync(`:host { --edge-plus-list-growth: ${growth}px; }\n${styles}`);
    shadowRoot.adoptedStyleSheets.push(styleSheet);
    if (isSortingVoices) {
      voices.prepend(prompt);
    }
    voicesContainer.prepend(languageField.container);
    if (hasProviderList) {
      voicesContainer.prepend(container);
    }
    voicesContainer.append(connect.container, account.container);
    if (outputs) {
      voicesContainer.append(outputs.container);
    }
    showVoice();

    // Gives the name of the provider in view, if no voice of it is in use, for the run that takes this
    // one's place.
    const remove = () => {
      leaving.abort();
      clearTimeout(telling);
      optionsWatcher.disconnect();
      pane.$fastController.unsubscribe(stateWatcher, "voiceOptionsPaneState");
      container.remove();
      languageField.container.remove();
      connect.container.remove();
      account.container.remove();
      outputs?.container.remove();
      prompt.remove();
      for (const option of voices.options) {
        option.disabled = false;
        setLabel(option, null);
      }
      shadowRoot.adoptedStyleSheets = shadowRoot.adoptedStyleSheets.filter((sheet) => sheet !== styleSheet);
      const optionInUse = [...voices.options].find(({ value }) => value === voiceInUse);
      if (optionInUse) {
        select(optionInUse);
      }
      delete globalThis[stateName];
      const wanted = providerWanted();
      return wanted === providerOf(voiceInUse) ? undefined : wanted.name;
    };
    const showAccounts = (known) => {
      accounts = known;
      showVoice();
    };
    const showEdgeVoiceDetails = (known) => {
      detailsOf = new Map(Object.entries(known));
      showVoice();
    };
    globalThis[stateName] = { remove, showAccounts, showEdgeVoiceDetails, showOutputs: outputs?.showOutputs };
  };

  const browsedName = globalThis[stateName]?.remove();
  const pane = document.querySelector("voice-options-pane");
  if (pane && (isSortingVoices || outputList)) {
    install(pane, listed.find(({ name }) => name === browsedName));
  }
}
