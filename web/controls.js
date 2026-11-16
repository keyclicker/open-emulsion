// The recipe's controls: built from `fields.js`, bound to a recipe
// object the page owns.

import { GROUPS, read, write } from "./fields.js";

/** Titles of the stock kinds, for the menus. */
const KIND_TITLES = {
  negative: "Camera negative",
  print_film: "Print film",
  paper: "Paper",
};

/** Whether the main pointer is a finger: sliders then follow it. */
const COARSE = matchMedia("(pointer: coarse)");

/** `value` on a slider's scale: within its range, on one of its steps. */
function snap(value, { min, max, step }) {
  const steps = Math.round((value - min) / step);
  const digits = (String(step).split(".")[1] ?? "").length;
  const snapped = Number((min + steps * step).toFixed(digits));

  return Math.min(max, Math.max(min, snapped));
}

/** Make an element with properties and children. */
function el(tag, properties = {}, ...children) {
  const node = Object.assign(document.createElement(tag), properties);
  node.append(...children);

  return node;
}

/** A menu entry. */
function option(value, textContent = value) {
  return el("option", { value, textContent });
}

/**
 * Show `value` in a menu. One the menu does not list (a frame width
 * in mm, a light typed in) is listed first.
 */
function choose(menu, value) {
  if (![...menu.options].some((entry) => entry.value === value)) {
    menu.prepend(option(value));
  }

  menu.value = value;
}

/** The menu entry of a text field that asks for a value to type in. */
const OTHER = "";

/** The controls of one recipe. */
export class Controls {
  /** What the engine offers: stocks, formats, defaults. */
  #catalog;

  /** Called with a field's path when the user changes it. */
  #onEdit;

  /** Where the hint of the control under the pointer is shown. */
  #explain;

  /** The recipe being edited. */
  #recipe;

  /** One per field: how to show the recipe's value in its control. */
  #bindings = [];

  /**
   * Build the controls into `form`. `explain` shows hints; `onEdit`
   * hears of every change, after the recipe has it.
   */
  constructor(form, explain, catalog, onEdit) {
    this.#catalog = catalog;
    this.#onEdit = onEdit;
    this.#explain = explain;

    for (const group of GROUPS) {
      form.append(this.#group(group));
    }
  }

  /** Edit `recipe` from now on, and show its values. */
  show(recipe) {
    this.#recipe = recipe;

    for (const binding of this.#bindings) {
      this.#refresh(binding);
    }
  }

  // -------------------------------------------------------------------
  // Layout
  // -------------------------------------------------------------------

  /** One part of the recipe: its main fields, then the rest folded. */
  #group({ title, about, fields }) {
    const main = fields.filter((field) => !field.more);
    const more = fields.filter((field) => field.more);

    const section = el(
      "fieldset",
      {},
      el("legend", {}, title, el("small", {}, about)),
      ...main.map((field) => this.#row(field)),
    );

    if (more.length > 0) {
      section.append(
        el(
          "details",
          {},
          el("summary", {}, "More"),
          ...more.map((field) => this.#row(field)),
        ),
      );
    }

    return section;
  }

  /** One field: its name, its control, its value in words. */
  #row(field) {
    const { input, control } = this.#control(field);
    const reset = el("button", {
      type: "button",
      className: "reset",
      title: "Back to its default",
    });
    const name = el(
      "span",
      { className: "name" },
      el("span", { className: "label", textContent: field.label }),
      reset,
    );
    const value = el("output");
    const row = el(
      "div",
      { className: `field ${field.kind}` },
      name,
      control,
      value,
    );
    row.dataset.field = field.path;
    input.setAttribute("aria-label", field.label);

    // The hint, where the eye is not in the way of the picture
    const explain = () => {
      this.#explain.replaceChildren(
        el("code", { textContent: field.path.replace(/\.\d$/, "") }),
        ` ${field.hint}`,
      );
    };
    row.addEventListener("pointerenter", explain);
    row.addEventListener("focusin", explain);

    // Back to "as the data says": its mark, or twice on the name
    const usual = () => {
      this.#edit(field, read(this.#catalog.defaults, field.path));
    };
    reset.addEventListener("click", usual);
    name.addEventListener("dblclick", (event) => {
      event.preventDefault();
      usual();
    });

    this.#bindings.push({ field, row, input, value });
    return row;
  }

  // -------------------------------------------------------------------
  // Controls
  // -------------------------------------------------------------------

  /**
   * The control of a field: `input` holds its value, `control` is
   * what goes on the page (the same element, or a wrapper).
   */
  #control(field) {
    switch (field.kind) {
      case "range":
        return this.#range(field);
      case "number":
        return this.#number(field);
      case "text":
        return this.#text(field);
      case "choice":
        return this.#choice(field);
      default:
        return this.#select(field);
    }
  }

  /** A slider. It reports while it moves. */
  #range(field) {
    const { min, max, step } = field;
    const input = el("input", { type: "range", min, max, step });
    const track = el("span", { className: "slide" }, input);

    input.addEventListener("input", () => {
      this.#edit(field, Number(input.value));
    });
    this.#follow(track, input, field);

    return { input, control: track };
  }

  /**
   * Under a finger a slider moves by as much as the finger does, from
   * where it stands: a touch that lands on it changes nothing, and
   * one that goes up or down scrolls the panel (`touch-action` in
   * `style.css`). A mouse keeps the browser's own slider.
   */
  #follow(track, input, field) {
    let from = null;

    track.addEventListener("pointerdown", (event) => {
      if (!COARSE.matches) {
        return;
      }

      track.setPointerCapture(event.pointerId);
      from = { x: event.clientX, value: Number(input.value) };
    });
    track.addEventListener("pointermove", (event) => {
      if (!from) {
        return;
      }

      const travel = (event.clientX - from.x) / track.clientWidth;
      const value = from.value + travel * (field.max - field.min);
      this.#edit(field, snap(value, field));
    });

    const release = () => {
      from = null;
    };
    track.addEventListener("pointerup", release);
    track.addEventListener("pointercancel", release);

    // A finger resting on the track is about to slide, not asking
    // for a menu
    track.addEventListener("contextmenu", (event) => {
      if (COARSE.matches) {
        event.preventDefault();
      }
    });
  }

  /** A whole number: a keypad of digits on glass. */
  #number(field) {
    const input = el("input", {
      type: "number",
      min: 0,
      step: 1,
      inputMode: "numeric",
      enterKeyHint: "done",
    });

    input.addEventListener("change", () => {
      this.#edit(field, Math.max(0, Math.round(Number(input.value))));
    });

    return { input, control: input };
  }

  /**
   * A name out of the usual ones, or any other: a menu, and a box to
   * type in that only "Other…" brings up (on glass a box is a
   * keyboard over the picture). Typed empty is the default.
   */
  #text(field) {
    const menu = el(
      "select",
      {},
      ...field.suggestions.map((value) => option(value)),
      option(OTHER, "Other…"),
    );
    const box = el("input", {
      type: "text",
      hidden: true,
      spellcheck: false,
      autocapitalize: "off",
      enterKeyHint: "done",
    });
    box.setAttribute("autocorrect", "off");
    box.setAttribute("aria-label", field.label);

    // The box takes the menu's place while it is typed in
    const swap = (typing) => {
      menu.hidden = typing;
      box.hidden = !typing;
    };

    menu.addEventListener("change", () => {
      if (menu.value !== OTHER) {
        this.#edit(field, menu.value);
        return;
      }

      box.value = read(this.#recipe, field.path);
      swap(true);
      box.focus();
      box.select();
    });

    // Back to the menu, showing what the recipe says
    const close = () => {
      swap(false);
      choose(menu, read(this.#recipe, field.path));
    };
    const commit = () => {
      const fallback = read(this.#catalog.defaults, field.path);
      this.#edit(field, box.value.trim() || fallback);
      close();
    };

    box.addEventListener("change", commit);
    box.addEventListener("blur", close);
    box.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        commit();
      }

      // Escape leaves the field as it was, whatever was typed
      if (event.key === "Escape") {
        box.value = read(this.#recipe, field.path);
        close();
      }
    });

    return {
      input: menu,
      control: el("span", { className: "text" }, menu, box),
    };
  }

  /** A few options, as buttons. */
  #choice(field) {
    const input = el("span", { className: "segments" });

    for (const option of field.options) {
      const button = el("button", { type: "button", textContent: option });
      button.addEventListener("click", () => this.#edit(field, option));

      input.append(button);
    }

    return { input, control: input };
  }

  /** A menu: fixed options, stocks or formats. */
  #select(field) {
    const input = el("select", {}, ...this.#options(field));

    input.addEventListener("change", () => this.#edit(field, input.value));

    return { input, control: input };
  }

  /** The entries of a menu. */
  #options(field) {
    switch (field.kind) {
      case "format":
        return this.#catalog.formats.map(({ name, width_mm, height_mm }) =>
          option(name, `${name} · ${width_mm} × ${height_mm} mm`),
        );

      case "stock": {
        const groups = field.kinds.map((kind) =>
          el(
            "optgroup",
            { label: KIND_TITLES[kind] },
            ...this.#catalog.stocks
              .filter((stock) => stock.kind === kind)
              .map((stock) => option(stock.id, stock.name)),
          ),
        );
        const none = option("none", "None: invert the scan");

        return field.none ? [...groups, none] : groups;
      }

      default:
        return field.options.map((value) => option(value));
    }
  }

  // -------------------------------------------------------------------
  // Recipe ↔ controls
  // -------------------------------------------------------------------

  /** The user set `field` to `value`. */
  #edit(field, value) {
    const same = value === read(this.#recipe, field.path);
    if (value === undefined || Number.isNaN(value) || same) {
      return;
    }

    write(this.#recipe, field.path, value);
    for (const binding of this.#bindings) {
      this.#refresh(binding);
    }

    this.#onEdit(field.path);
  }

  /** Show the recipe's value of a field in its control. */
  #refresh({ field, row, input, value }) {
    const current = read(this.#recipe, field.path);
    const usual = read(this.#catalog.defaults, field.path);

    switch (field.kind) {
      case "choice":
        for (const button of input.children) {
          button.classList.toggle("on", button.textContent === current);
        }
        break;

      case "range": {
        const share = (current - field.min) / (field.max - field.min);

        input.value = current;
        input.style.setProperty("--fill", `${100 * share}%`);
        value.textContent = field.show(current);
        break;
      }

      case "format":
      case "stock":
      case "select":
      case "text":
        choose(input, current);
        break;

      default:
        input.value = current;
    }

    row.classList.toggle("changed", usual !== "" && current !== usual);
    row.classList.toggle("unused", field.used?.(this.#recipe) === false);
  }
}
