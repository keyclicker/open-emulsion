// The dock of a narrow window: where three panels do not fit beside
// the picture, they share one place, one at a time, or fold away.
//
// Which sheet is open is `data-sheet` on the body; `style.css` shows
// that panel and decides where the dock sits (beside the picture in
// a wide window, under it in a tall one). A wide enough window shows
// all three panels and no tabs: this state then changes nothing.

/** The panels a narrow window shows one at a time. */
export class Dock {
  /** The tabs: one button per sheet, `data-sheet` naming it. */
  #tabs;

  /** Wire the buttons under `tabs`, and open `first`. */
  constructor(tabs, first) {
    this.#tabs = [...tabs.querySelectorAll("button")];

    for (const tab of this.#tabs) {
      tab.addEventListener("click", () => this.toggle(tab.dataset.sheet));
    }
    this.open(first);
  }

  /** The sheet that is open; empty when the dock is folded. */
  get sheet() {
    return document.body.dataset.sheet;
  }

  /** Open `sheet`; an empty name folds the dock. */
  open(sheet) {
    document.body.dataset.sheet = sheet;

    for (const tab of this.#tabs) {
      const on = tab.dataset.sheet === sheet;

      tab.classList.toggle("on", on);
      tab.setAttribute("aria-pressed", on);
    }
  }

  /** Open `sheet`, or fold the dock if it is the one open. */
  toggle(sheet) {
    this.open(this.sheet === sheet ? "" : sheet);
  }
}
