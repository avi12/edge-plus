(element, title, onPick) => {
  // The "Language" field of the box: a text box that completes what is typed from a list of
  // languages, with an arrow that opens all of them. The keyboard stays in the text box throughout.
  // Text that is no language picks nothing: once the text box is left, it says the current one again.
  "use strict";
  const placeholder = "Type to find a language";
  const arrowLabel = "Show all languages";
  let languages = [];
  let current = "";
  // The option that the arrow keys are at.
  let active;

  const input = element("input", {
    type: "text",
    role: "combobox",
    ariaLabel: title,
    ariaAutoComplete: "list",
    ariaExpanded: "false",
    autocomplete: "off",
    spellcheck: false,
    placeholder,
  });
  const arrow = element("button", { type: "button", tabIndex: -1, ariaLabel: arrowLabel });
  const options = element("div", {
    className: "edge-plus-languages",
    role: "listbox",
    ariaLabel: title,
    popover: "manual",
  });
  input.ariaControlsElements = [options];
  const container = element("div", { className: "edge-plus-list-container", hidden: true }, [
    element("div", { className: "voice-title", textContent: title }),
    element("div", { className: "edge-plus-language" }, [input, arrow]),
    options,
  ]);

  const isOpen = () => options.matches(":popover-open");
  const isSame = (first, second) => first.toLocaleLowerCase() === second.toLocaleLowerCase();
  // Those that have the text anywhere; all of them for none, or for the whole name of one.
  const matching = (text) => {
    const wanted = text.trim().toLocaleLowerCase();
    const isNarrowing = wanted && !languages.includes(text);
    return isNarrowing ? languages.filter((name) => name.toLocaleLowerCase().includes(wanted)) : languages;
  };

  const activate = (option) => {
    if (active) {
      active.ariaSelected = "false";
    }
    active = option;
    input.ariaActiveDescendantElement = option ?? null;
    if (option) {
      option.ariaSelected = "true";
    }
  };
  const step = (option) => {
    if (option) {
      activate(option);
      option.scrollIntoView({ block: "nearest", container: "nearest" });
    }
  };
  const close = () => {
    options.hidePopover();
    input.ariaExpanded = "false";
    activate();
  };
  const open = (names) => {
    if (names.length === 0) {
      close();
      return;
    }
    options.replaceChildren(...names.map((name) => element("div", {
      className: name === current ? "edge-plus-current" : "",
      role: "option",
      ariaSelected: "false",
      textContent: name,
    })));
    options.showPopover();
    input.ariaExpanded = "true";
    step(options.children[Math.max(0, names.indexOf(input.value))]);
  };
  const choose = (name) => {
    close();
    input.value = name;
    onPick(name);
  };

  // What a key does here; undefined when it is not for the list.
  const actionOf = (key) => {
    if (!isOpen()) {
      return key === "ArrowDown" ? () => open(matching(input.value)) : undefined;
    }
    return {
      ArrowDown: () => step(active.nextElementSibling),
      ArrowUp: () => step(active.previousElementSibling),
      Enter: () => choose(active.textContent),
      Escape: close,
    }[key];
  };
  input.addEventListener("keydown", (event) => {
    const act = event.isComposing ? undefined : actionOf(event.key);
    if (act) {
      // Escape anywhere in the box closes the box.
      event.stopPropagation();
      event.preventDefault();
      act();
    }
  });
  input.addEventListener("input", () => open(matching(input.value)));
  input.addEventListener("focus", () => input.select());
  input.addEventListener("click", () => {
    if (isOpen()) {
      return;
    }
    // The click has put the caret into the text that the focus had selected.
    if (input.value === current) {
      input.select();
    }
    open(matching(input.value));
  });
  input.addEventListener("blur", () => {
    const named = languages.find((name) => isSame(name, input.value.trim())) ?? current;
    close();
    input.value = current;
    // Not as the box closes: nothing was asked for then.
    if (named !== current && document.hasFocus()) {
      choose(named);
    }
  });

  arrow.addEventListener("click", () => {
    if (isOpen()) {
      close();
      return;
    }
    input.focus();
    open(languages);
  });
  // The keyboard stays in the text box.
  for (const pressed of [arrow, options]) {
    pressed.addEventListener("mousedown", (event) => event.preventDefault());
  }
  const optionAt = ({ target }) => target.closest("[role=option]");
  options.addEventListener("mousemove", (event) => activate(optionAt(event) ?? active));
  options.addEventListener("click", (event) => {
    const option = optionAt(event);
    if (option) {
      choose(option.textContent);
    }
  });

  return {
    container,
    // No `names` for a provider that needs no field.
    show(names, name) {
      const isAnother = name !== current;
      languages = names;
      current = name;
      container.hidden = names.length === 0;
      // Edge tells of its voices at any time: what is being typed stays.
      if (isAnother || !input.matches(":focus")) {
        input.value = name;
      }
    },
  };
}
