// The recipe's controls: built from `fields.js`, bound to a recipe
// object the page owns.

import { GROUPS, read, write } from "./fields.js";

/** Titles of the stock kinds, for the menus. */
const KIND_TITLES = {
  negative: "Camera negative",
  print_film: "Print film",
  paper: "Paper",
};

/** Make an element with properties and children. */
function el(tag, properties = {}, ...children) {
  const node = Object.assign(document.createElement(tag), properties);
  node.append(...children);

  return node;
}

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
    const name = el("span", { className: "name", textContent: field.label });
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

    // Back to "as the data says"
    name.addEventListener("dblclick", (event) => {
      event.preventDefault();
      this.#edit(field, read(this.#catalog.defaults, field.path));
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

    input.addEventListener("input", () => {
      this.#edit(field, Number(input.value));
    });

    return { input, control: input };
  }

  /** A whole number. */
  #number(field) {
    const input = el("input", { type: "number", min: 0, step: 1 });

    input.addEventListener("change", () => {
      this.#edit(field, Math.max(0, Math.round(Number(input.value))));
    });

    return { input, control: input };
  }

  /** Free text with suggestions. Empty is the default. */
  #text(field) {
    const list = el(
      "datalist",
      { id: `suggest-${field.path}` },
      ...field.suggestions.map((value) => el("option", { value })),
    );
    const input = el("input", { type: "text", spellcheck: false });
    input.setAttribute("list", list.id);

    input.addEventListener("change", () => {
      const fallback = read(this.#catalog.defaults, field.path);
      this.#edit(field, input.value.trim() || fallback);
    });

    return { input, control: el("span", { className: "text" }, input, list) };
  }

  /** A few options, as buttons. */
  #choice(field) {
    const input = el("span", { className: "choice" });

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
    const option = (value, textContent = value) =>
      el("option", { value, textContent });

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
    if (value === undefined || Number.isNaN(value)) {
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

      case "range":
        input.value = current;
        value.textContent = field.show(current);
        break;

      case "format":
      case "stock":
      case "select":
        // A value the menu does not list (a frame width in mm, say)
        if (![...input.options].some((o) => o.value === current)) {
          input.append(el("option", { value: current, textContent: current }));
        }
        input.value = current;
        break;

      default:
        input.value = current;
    }

    row.classList.toggle("changed", usual !== "" && current !== usual);
    row.classList.toggle("unused", field.used?.(this.#recipe) === false);
  }
}
