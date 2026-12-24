const TABLES = "table, [role='table'], .experiment-table-group";
let tip: HTMLElement | null = null;

function cutOff(target: EventTarget | null): HTMLElement | null {
  const table = target instanceof Element ? target.closest(TABLES) : null;
  for (let element = table && target instanceof Element ? target : null; element && table?.contains(element); element = element.parentElement) {
    if (!(element instanceof HTMLElement)) continue;
    if (element.title) return null;
    if (element.textContent.trim() && element.scrollWidth > element.clientWidth && getComputedStyle(element).textOverflow === "ellipsis") return element;
  }
  return null;
}

function hide() {
  if (tip?.matches(":popover-open")) tip.hidePopover();
}

window.addEventListener("mouseover", (event) => {
  const element = cutOff(event.target);
  if (!element) {
    hide();
    return;
  }
  if (!tip) {
    tip = document.createElement("span");
    tip.popover = "manual";
    tip.setAttribute("aria-hidden", "true");
    tip.className = "pointer-events-none fixed inset-auto m-0 w-max max-w-96 whitespace-pre-line break-words rounded-sm border-0 bg-text px-2 py-1.5 font-sans text-sm font-normal leading-snug text-background shadow-control-subtle";
    document.body.append(tip);
  }
  tip.textContent = element.textContent.trim();
  if (!tip.matches(":popover-open")) tip.showPopover();
  const anchor = element.getBoundingClientRect();
  const bounds = tip.getBoundingClientRect();
  const left = Math.max(8, Math.min(anchor.left, window.innerWidth - bounds.width - 8));
  const above = anchor.top - bounds.height - 6;
  tip.style.left = `${left}px`;
  tip.style.top = `${Math.max(8, above >= 8 ? above : anchor.bottom + 6)}px`;
});
window.addEventListener("scroll", hide, true);
window.addEventListener("resize", hide);
window.addEventListener("pointerdown", hide, true);
window.addEventListener("keydown", hide, true);
document.documentElement.addEventListener("mouseleave", hide);
