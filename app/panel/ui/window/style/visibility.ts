/** The class of `visibility.css` that hides an element but keeps its room, or nothing: for a `class="x {invisibleWhen(isHidden)}"`. */
export function invisibleWhen(isHidden: boolean) {
  if (isHidden) {
    return "invisible";
  }

  return "";
}

/** The class of `visibility.css` that makes an element see-through but keeps its room, or nothing. */
export function transparentWhen(isHidden: boolean) {
  if (isHidden) {
    return "transparent";
  }

  return "";
}
