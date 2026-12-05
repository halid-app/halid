/** Scrolls `scroller` the least that shows `el` whole; `el`'s offset parent is the scroller. */
export function keepInView(scroller: HTMLElement, el: HTMLElement) {
  if (el.offsetTop < scroller.scrollTop) scroller.scrollTop = el.offsetTop;
  else if (el.offsetTop + el.offsetHeight > scroller.scrollTop + scroller.clientHeight)
    scroller.scrollTop = el.offsetTop + el.offsetHeight - scroller.clientHeight;
}
