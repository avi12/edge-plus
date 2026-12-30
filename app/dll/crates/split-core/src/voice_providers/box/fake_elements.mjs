// The elements of the page that fake_voice_box.mjs plays, with as much of each as the scripts use.

// What the page saw in this step.
export const seen = {
  // How often a label or the pick in a list was set, which would close it if it were open.
  listWrites: 0,
  // Whether the last key pressed in the text box was kept from Edge's own box.
  isKeyTaken: false,
};

export class FakeElement extends EventTarget {
  attributes = new Map();
  children = [];
  dataset = {};
  parent = null;

  append(...added) {
    this.insertAt(this.children.length, added);
  }

  get firstElementChild() {
    return this.children[0] ?? null;
  }

  replaceChildren(...wanted) {
    this.children = [];
    this.append(...wanted);
  }

  prepend(...added) {
    this.insertAt(0, added);
  }

  insertAt(index, added) {
    this.children.splice(index, 0, ...added);
    for (const child of added) {
      child.parent = this;
    }
  }

  remove() {
    if (this.parent) {
      this.parent.children = this.parent.children.filter((child) => child !== this);
      this.parent = null;
    }
  }

  getAttribute(name) {
    return this.attributes.get(name) ?? null;
  }

  setAttribute(name, value) {
    this.attributes.set(name, value);
  }

  removeAttribute(name) {
    this.attributes.delete(name);
  }

  matches(selector) {
    return selector === ":popover-open" && this.isOpen;
  }

  // The list of languages is a popover.
  isOpen = false;

  showPopover() {
    this.isOpen = true;
  }

  hidePopover() {
    this.isOpen = false;
  }

  get nextElementSibling() {
    return this.parent.children[this.parent.children.indexOf(this) + 1] ?? null;
  }

  get previousElementSibling() {
    return this.parent.children[this.parent.children.indexOf(this) - 1] ?? null;
  }

  closest() {
    return this;
  }

  scrollIntoView() {}
}

// One on a child, as its parent hears of it.
export class ClickOn extends Event {
  constructor(clicked) {
    super("click");
    this.clicked = clicked;
  }

  get target() {
    return this.clicked;
  }
}

class FakeInput extends FakeElement {
  value = "";
  isFocused = false;

  matches(selector) {
    return selector === ":focus" && this.isFocused;
  }

  select() {}

  focus() {
    this.isFocused = true;
    this.dispatchEvent(new Event("focus"));
  }

  blur() {
    this.isFocused = false;
    this.dispatchEvent(new Event("blur"));
  }

  write(text) {
    if (!this.isFocused) {
      this.focus();
    }
    this.value = text;
    this.dispatchEvent(new Event("input"));
  }

  press(key) {
    const event = Object.assign(new Event("keydown", { cancelable: true }), { key });
    this.dispatchEvent(event);
    seen.isKeyTaken = event.defaultPrevented;
  }
}

export class FakeOption extends FakeElement {
  disabled = false;

  setAttribute(name, value) {
    seen.listWrites++;
    super.setAttribute(name, value);
  }

  removeAttribute(name) {
    seen.listWrites++;
    super.removeAttribute(name);
  }

  set selected(isSelected) {
    seen.listWrites++;
    this.parent.shownOption = isSelected ? this : null;
  }
}

export class FakeSelect extends FakeElement {
  shownOption = null;

  get options() {
    return this.children.filter((child) => child instanceof FakeOption);
  }

  get selectedOptions() {
    return [this.shownOption].filter(Boolean);
  }

  get value() {
    return this.shownOption?.value ?? "";
  }

  set value(wanted) {
    this.shownOption = this.options.find(({ value }) => value === wanted) ?? null;
  }

  // As a user does.
  pick(value) {
    this.value = value;
    this.dispatchEvent(new Event("change"));
  }

  // As a letter typed on the closed list does: the next enabled option, displayed or not.
  type(letter) {
    const start = this.options.indexOf(this.shownOption) + 1;
    const inTurn = [...this.options.slice(start), ...this.options.slice(0, start)];
    const found = inTurn.find(({ disabled, value }) => !disabled && value.startsWith(letter));
    if (found && found !== this.shownOption) {
      this.pick(found.value);
    }
  }
}

const elements = { input: FakeInput, option: FakeOption, select: FakeSelect };
export const createElement = (tag) => new (elements[tag] ?? FakeElement)();
