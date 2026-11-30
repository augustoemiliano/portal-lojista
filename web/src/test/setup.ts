/**
 * jsdom has no HTMLDialogElement.showModal/close. This minimal stand-in covers what the
 * components rely on: the open state, the `close` event, and Esc firing `cancel` then closing
 * the topmost modal, as browsers do. Focus containment itself is the browser's job (showModal
 * makes the page inert) and is checked by hand in a real browser.
 */
const proto = HTMLDialogElement.prototype as HTMLDialogElement & { __modal?: boolean };
const modalStack: HTMLDialogElement[] = [];

if (typeof proto.showModal !== "function") {
  Object.defineProperty(proto, "open", {
    configurable: true,
    get(this: HTMLDialogElement) {
      return this.hasAttribute("open");
    },
    set(this: HTMLDialogElement, v: boolean) {
      this.toggleAttribute("open", v);
    },
  });

  proto.showModal = function (this: HTMLDialogElement) {
    if (this.open) return;
    this.setAttribute("open", "");
    modalStack.push(this);
  };
  proto.show = function (this: HTMLDialogElement) {
    this.setAttribute("open", "");
  };
  proto.close = function (this: HTMLDialogElement) {
    if (!this.open) return;
    this.removeAttribute("open");
    const i = modalStack.indexOf(this);
    if (i >= 0) modalStack.splice(i, 1);
    this.dispatchEvent(new Event("close"));
  };

  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    const top = modalStack[modalStack.length - 1];
    if (!top) return;
    const cancel = new Event("cancel", { cancelable: true });
    if (top.dispatchEvent(cancel)) top.close();
  });
}
