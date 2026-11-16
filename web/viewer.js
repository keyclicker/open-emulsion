// The picture: the developed image on a canvas, the scene under it
// for comparison, and how the two are sized and moved on screen.
//
// Every gesture comes through pointer events, and the viewport has
// `touch-action: none`: a finger moves the picture, never the page.
//
// - drag the divider      move the split between scene and film
// - drag                  pan, once the picture is larger than its room
// - two fingers           zoom about them, and pan with them
// - ctrl + wheel, wheel   zoom about the pointer; pan
// - double tap            1:1 at that point, and back to fit
// - hold                  the scene alone, for as long as it is held

/** Largest zoom, in screen pixels per pixel of the picture. */
const MAGNIFY = 8;

/** How long a pointer must rest on the picture to show the scene, ms. */
const HOLD_MS = 280;

/** The longest a tap lasts, and the longest between two of a pair, ms. */
const TAP_MS = 320;

/** How far a pointer may stray and still be a tap or a hold, px. */
const SLOP = 8;

/**
 * The most one wheel event zooms, as wheel travel in px: a mouse's
 * notch is a hundred of them, a trackpad's pinch a few at a time.
 */
const NOTCH = 24;

/** Draw RGBA bytes on a canvas of their own size. */
function paint(canvas, { width, height, data }) {
  canvas.width = width;
  canvas.height = height;

  const pixels = new ImageData(new Uint8ClampedArray(data), width, height);
  canvas.getContext("2d").putImageData(pixels, 0, 0);
}

/** Where a pointer event happened, in the window. */
const point = (event) => ({ x: event.clientX, y: event.clientY });

/** Distance between two points. */
const apart = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);

/** The point halfway between two. */
const between = (a, b) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

/** The picture and its comparison. */
export class Viewer {
  /** Called with whether the picture is zoomed, when that changes. */
  onZoom = () => {};

  /** The room the picture is shown in. */
  #viewport;

  /** The picture: both canvases and the divider. */
  #picture;

  /** The scene with no film, shown left of the divider. */
  #before;

  /** The developed picture. */
  #after;

  /** Size of the picture in its own pixels. */
  #size = { width: 0, height: 0 };

  /** CSS pixels per pixel of the picture; `null` fits the room. */
  #scale = null;

  /** Where the picture's centre is, from the room's, CSS pixels. */
  #offset = { x: 0, y: 0 };

  /** The pointers down on the viewport, by id: where each last was. */
  #pointers = new Map();

  /** The press under way: where and when it began, whether it moved. */
  #press = null;

  /** The timer that turns a press into a hold. */
  #hold;

  /** The last tap: where and when. */
  #tap = null;

  /** Find the picture's parts under `viewport`. */
  constructor(viewport) {
    this.#viewport = viewport;
    this.#picture = viewport.querySelector(".picture");
    this.#before = viewport.querySelector("#before");
    this.#after = viewport.querySelector("#after");

    new ResizeObserver(() => this.#layout()).observe(viewport);
    this.#drag(viewport.querySelector(".divider"));
    this.#gestures();
  }

  /** Show a developed frame. A frame of another size starts at fit. */
  showAfter(frame) {
    const { width, height } = this.#size;
    if (frame.width !== width || frame.height !== height) {
      this.#size = { width: frame.width, height: frame.height };
      this.#scale = null;
    }

    paint(this.#after, frame);
    this.#picture.hidden = false;
    this.#layout();
  }

  /** Show the scene the frames are developed from. */
  showBefore(frame) {
    paint(this.#before, frame);
  }

  /** Whether the picture is split into scene and film. */
  get comparing() {
    return this.#picture.classList.contains("comparing");
  }

  set comparing(on) {
    this.#picture.classList.toggle("comparing", on);
  }

  /** Whether the picture is shown at another size than fit. */
  get zoomed() {
    return this.#scale !== null;
  }

  /** Pixel for pixel about the middle of the room, or back to fit. */
  toggleZoom(at = { x: 0, y: 0 }) {
    this.#zoom(this.zoomed ? 0 : this.#native(), at);
  }

  // -------------------------------------------------------------------
  // Size and place on screen
  // -------------------------------------------------------------------

  /** CSS pixels per pixel of the picture at 1:1 on this screen. */
  #native() {
    return 1 / window.devicePixelRatio;
  }

  /**
   * The scale that fits the room. Never above 1:1: a pixel is a patch
   * of film, and stretching it by default would show grain that is
   * not there.
   */
  #fit() {
    const room = this.#viewport.getBoundingClientRect();
    const { width, height } = this.#size;

    return Math.min(room.width / width, room.height / height, this.#native());
  }

  /** `point`, from the middle of the room. */
  #fromCentre({ x, y }) {
    const room = this.#viewport.getBoundingClientRect();

    return {
      x: x - room.left - room.width / 2,
      y: y - room.top - room.height / 2,
    };
  }

  /**
   * Zoom to `scale`, keeping what is under `at` (from the middle of
   * the room) under it. At fit or below, the picture fits again.
   */
  #zoom(scale, at) {
    const fit = this.#fit();
    const from = this.#scale ?? fit;
    const to = Math.min(scale, MAGNIFY * this.#native());

    if (to <= fit * 1.01) {
      this.#scale = null;
      this.#offset = { x: 0, y: 0 };
    } else {
      this.#scale = to;
      this.#offset = {
        x: at.x - ((at.x - this.#offset.x) * to) / from,
        y: at.y - ((at.y - this.#offset.y) * to) / from,
      };
    }

    this.#layout();
    this.onZoom(this.zoomed);
  }

  /** Move the picture by `dx`, `dy` CSS pixels, as far as it can go. */
  #pan(dx, dy) {
    this.#offset.x += dx;
    this.#offset.y += dy;

    this.#layout();
  }

  /** Size and place the picture in its room. */
  #layout() {
    const { width, height } = this.#size;
    if (width === 0) {
      return;
    }

    const room = this.#viewport.getBoundingClientRect();
    const scale = this.#scale ?? this.#fit();
    const shown = { width: width * scale, height: height * scale };

    // No further than its edges: it cannot be dragged out of the room
    const reach = (size, space) => Math.max(0, (size - space) / 2);
    const clamp = (value, limit) => Math.min(limit, Math.max(-limit, value));
    this.#offset = {
      x: clamp(this.#offset.x, reach(shown.width, room.width)),
      y: clamp(this.#offset.y, reach(shown.height, room.height)),
    };

    const { x, y } = this.#offset;
    this.#picture.style.width = `${shown.width}px`;
    this.#picture.style.height = `${shown.height}px`;
    this.#picture.style.transform =
      `translate(calc(-50% + ${x}px), calc(-50% + ${y}px))`;

    // Past 1:1 the pixels are shown as the squares they are
    const magnified = scale > this.#native() * 1.01;
    this.#picture.classList.toggle("magnified", magnified);
    this.#viewport.classList.toggle("zoomed", this.zoomed);
  }

  // -------------------------------------------------------------------
  // The divider
  // -------------------------------------------------------------------

  /** Let a pointer drag the divider across the picture. */
  #drag(divider) {
    const move = (event) => {
      const box = this.#picture.getBoundingClientRect();
      const share = (event.clientX - box.left) / box.width;
      const clamped = Math.min(1, Math.max(0, share));

      this.#picture.style.setProperty("--split", `${100 * clamped}%`);
    };
    const drop = () => divider.removeEventListener("pointermove", move);

    divider.addEventListener("pointerdown", (event) => {
      // The divider's alone: not a pan, a tap or a hold
      event.stopPropagation();

      divider.setPointerCapture(event.pointerId);
      divider.addEventListener("pointermove", move);
    });
    divider.addEventListener("pointerup", drop);
    divider.addEventListener("pointercancel", drop);
  }

  // -------------------------------------------------------------------
  // Pan, zoom, tap, hold
  // -------------------------------------------------------------------

  /** Listen to the pointers and the wheel on the viewport. */
  #gestures() {
    const viewport = this.#viewport;

    viewport.addEventListener("pointerdown", (event) => this.#down(event));
    viewport.addEventListener("pointermove", (event) => this.#move(event));
    viewport.addEventListener("pointerup", (event) => this.#up(event));
    viewport.addEventListener("pointercancel", (event) => this.#up(event));

    viewport.addEventListener("wheel", (event) => this.#wheel(event), {
      passive: false,
    });

    // A long touch is a hold here, not a request for a menu
    viewport.addEventListener("contextmenu", (event) => {
      if (this.#press?.touch) {
        event.preventDefault();
      }
    });
  }

  /** A pointer came down: a press begins, or a pinch. */
  #down(event) {
    if (event.pointerType === "mouse" && event.button !== 0) {
      return;
    }

    this.#viewport.setPointerCapture(event.pointerId);
    this.#pointers.set(event.pointerId, point(event));
    clearTimeout(this.#hold);

    if (this.#pointers.size > 1) {
      // Two fingers are a pinch, whatever the first one meant
      this.#peek(false);
      this.#press.moved = true;
      return;
    }

    this.#press = {
      at: point(event),
      time: event.timeStamp,
      touch: event.pointerType === "touch",
      moved: false,
    };
    this.#hold = setTimeout(() => this.#peek(true), HOLD_MS);
  }

  /** A pointer moved: pan with one, zoom and pan with two. */
  #move(event) {
    const last = this.#pointers.get(event.pointerId);
    if (!last) {
      return;
    }
    const now = point(event);

    if (this.#pointers.size === 1) {
      const strayed = apart(now, this.#press.at) > SLOP;
      if (!this.#press.moved && !strayed) {
        return;
      }

      // A hold that began stays a hold; else this is a drag
      this.#press.moved = true;
      clearTimeout(this.#hold);
      if (!this.#peeking) {
        this.#pan(now.x - last.x, now.y - last.y);
      }
    } else if (this.#pointers.size === 2) {
      const [other] = [...this.#pointers]
        .filter(([id]) => id !== event.pointerId)
        .map(([, where]) => where);
      const middle = { from: between(last, other), to: between(now, other) };
      const spread = apart(now, other) / Math.max(1, apart(last, other));

      this.#zoom(
        (this.#scale ?? this.#fit()) * spread,
        this.#fromCentre(middle.from),
      );
      this.#pan(middle.to.x - middle.from.x, middle.to.y - middle.from.y);
    }

    this.#pointers.set(event.pointerId, now);
  }

  /** A pointer left: the end of a hold, of a tap, or of a finger. */
  #up(event) {
    if (!this.#pointers.delete(event.pointerId)) {
      return;
    }
    clearTimeout(this.#hold);

    const press = this.#press;
    const held = this.#peeking;
    this.#peek(false);

    if (this.#pointers.size > 0 || !press) {
      return;
    }
    this.#press = null;

    const quick = event.timeStamp - press.time < TAP_MS;
    if (event.type !== "pointerup" || press.moved || held || !quick) {
      return;
    }

    // The second tap of a pair zooms where it lands
    const again =
      this.#tap &&
      event.timeStamp - this.#tap.time < TAP_MS &&
      apart(press.at, this.#tap.at) < 5 * SLOP;

    this.#tap = again ? null : { at: press.at, time: event.timeStamp };
    if (again) {
      this.toggleZoom(this.#fromCentre(press.at));
    }
  }

  /** The wheel pans; with ctrl (or a trackpad's pinch) it zooms. */
  #wheel(event) {
    // Mice report lines, trackpads pixels
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;

    if (event.ctrlKey) {
      event.preventDefault();

      const scale = this.#scale ?? this.#fit();
      const travel = Math.min(NOTCH, Math.abs(unit * event.deltaY));
      const factor = Math.exp(-0.01 * Math.sign(event.deltaY) * travel);

      this.#zoom(scale * factor, this.#fromCentre(point(event)));
    } else if (this.zoomed) {
      event.preventDefault();

      this.#pan(-unit * event.deltaX, -unit * event.deltaY);
    }
  }

  /** Whether the scene alone is showing, under a hold. */
  get #peeking() {
    return this.#picture.classList.contains("peeking");
  }

  /** Show the scene alone, or the picture as it was. */
  #peek(on) {
    this.#picture.classList.toggle("peeking", on);
  }
}
