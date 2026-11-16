// The picture: the developed image on a canvas, the scene under it
// for comparison, and how the two are sized on screen.

/** Draw RGBA bytes on a canvas of their own size. */
function paint(canvas, { width, height, data }) {
  canvas.width = width;
  canvas.height = height;

  const pixels = new ImageData(new Uint8ClampedArray(data), width, height);
  canvas.getContext("2d").putImageData(pixels, 0, 0);
}

/** The picture and its comparison. */
export class Viewer {
  /** The scrolling area around the picture. */
  #viewport;

  /** The picture: both canvases and the divider. */
  #picture;

  /** The scene with no film, shown left of the divider. */
  #before;

  /** The developed picture. */
  #after;

  /** Size of the picture in its own pixels. */
  #size = { width: 0, height: 0 };

  /** Whether a pixel of the picture is a pixel of the screen. */
  #actual = false;

  /** Find the picture's parts under `viewport`. */
  constructor(viewport) {
    this.#viewport = viewport;
    this.#picture = viewport.querySelector(".picture");
    this.#before = viewport.querySelector("#before");
    this.#after = viewport.querySelector("#after");

    new ResizeObserver(() => this.#layout()).observe(viewport);
    this.#drag(viewport.querySelector(".divider"));
  }

  /** Show a developed frame. */
  showAfter(frame) {
    paint(this.#after, frame);

    this.#size = { width: frame.width, height: frame.height };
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

  /** Whether the picture is shown pixel for pixel. */
  get actual() {
    return this.#actual;
  }

  set actual(on) {
    this.#actual = on;
    this.#viewport.classList.toggle("actual", on);
    this.#layout();
  }

  // -------------------------------------------------------------------
  // Size on screen
  // -------------------------------------------------------------------

  /**
   * Size the picture: pixel for pixel, or as much smaller as the
   * viewport asks. Never larger: a pixel is a patch of film, and
   * stretching it would draw grain that is not there.
   */
  #layout() {
    const { width, height } = this.#size;
    if (width === 0) {
      return;
    }

    // Canvas pixels per CSS pixel on this screen
    const native = 1 / window.devicePixelRatio;
    const room = this.#viewport.getBoundingClientRect();
    const fit = Math.min(room.width / width, room.height / height);
    const scale = this.#actual ? native : Math.min(fit, native);

    this.#picture.style.width = `${width * scale}px`;
    this.#picture.style.height = `${height * scale}px`;
  }

  // -------------------------------------------------------------------
  // The divider
  // -------------------------------------------------------------------

  /** Let the pointer drag the divider across the picture. */
  #drag(divider) {
    const move = (event) => {
      const box = this.#picture.getBoundingClientRect();
      const share = (event.clientX - box.left) / box.width;
      const clamped = Math.min(1, Math.max(0, share));

      this.#picture.style.setProperty("--split", `${100 * clamped}%`);
    };

    divider.addEventListener("pointerdown", (event) => {
      divider.setPointerCapture(event.pointerId);
      divider.addEventListener("pointermove", move);
    });
    divider.addEventListener("pointerup", () => {
      divider.removeEventListener("pointermove", move);
    });
  }
}
