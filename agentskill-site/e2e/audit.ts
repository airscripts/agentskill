import type { Page } from "@playwright/test";

/**
 * Finds accessibility problems that a browser can measure: contrast, names, heading order, unique
 * identifiers, reachable scroll areas, and the size of targets.
 */
export function audit(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const problems: string[] = [];

    const all = [...document.querySelectorAll<HTMLElement>("body *")];
    const visible = all.filter((element) => element.checkVisibility({ visibilityProperty: true }));

    function name(element: Element): string {
      const text = element.textContent?.trim().replaceAll(/\s+/g, " ").slice(0, 40);

      return `${element.tagName.toLowerCase()}.${element.className} "${text}"`;
    }

    // A canvas turns every notation of a color into numbers.
    const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;

    function channels(color: string): number[] {
      canvas.clearRect(0, 0, 1, 1);
      canvas.fillStyle = color;
      canvas.fillRect(0, 0, 1, 1);

      return [...canvas.getImageData(0, 0, 1, 1).data];
    }

    function luminance(color: number[]): number {
      const [red, green, blue] = color.slice(0, 3).map((channel) => {
        const value = channel / 255;

        return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
      });

      return 0.2126 * red! + 0.7152 * green! + 0.0722 * blue!;
    }

    function background(element: Element | null): number[] {
      for (let current = element; current; current = current.parentElement) {
        const style = getComputedStyle(current);

        // The only gradient goes to this color, its lightest one.
        const color = style.backgroundImage.includes("gradient")
          ? style.getPropertyValue("--band-bottom")
          : style.backgroundColor;

        const value = channels(color);

        if (value[3] === 255) {
          return value;
        }
      }

      return [255, 255, 255, 255];
    }

    for (const element of visible) {
      const hasText = [...element.childNodes].some(
        (node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim(),
      );

      if (!hasText || element.closest(".hidden-text, .skip")) {
        continue;
      }

      const style = getComputedStyle(element);
      const text = luminance(channels(style.color));
      const behind = luminance(background(element));
      const contrast = (Math.max(text, behind) + 0.05) / (Math.min(text, behind) + 0.05);

      if (contrast < 4.5) {
        problems.push(`Contrast ${contrast.toFixed(2)}: ${name(element)}`);
      }
    }

    let level = 0;

    for (const heading of visible.filter((element) => /^H[1-6]$/.test(element.tagName))) {
      const next = Number(heading.tagName[1]);

      if (next > level + 1) {
        problems.push(`Heading skips a level: ${name(heading)}`);
      }

      level = next;
    }

    const identifiers = all.map(({ id }) => id).filter(Boolean);

    for (const id of new Set(identifiers)) {
      if (identifiers.filter((other) => other === id).length > 1) {
        problems.push(`Identifier is not unique: ${id}`);
      }
    }

    for (const element of all.filter((candidate) => candidate.hasAttribute("aria-labelledby"))) {
      if (!document.getElementById(element.getAttribute("aria-labelledby")!)) {
        problems.push(`Label is missing: ${name(element)}`);
      }
    }

    for (const element of visible) {
      const overflow = getComputedStyle(element).overflowX;

      if (
        (overflow === "auto" || overflow === "scroll") &&
        element.scrollWidth > element.clientWidth &&
        element.tabIndex < 0
      ) {
        problems.push(`Scroll area is out of reach of the keyboard: ${name(element)}`);
      }
    }

    for (const element of visible.filter((candidate) => candidate.matches("a, button, summary"))) {
      if (!element.textContent?.trim() && !element.getAttribute("aria-label")) {
        problems.push(`Control has no name: ${element.outerHTML.slice(0, 80)}`);
      }

      const { height, width } = element.getBoundingClientRect();
      const inText = element.matches("p a, td a, li a, pre a") && !element.closest("nav");
      const smallest = element.matches("button, .button, .site-header a, .site-footer a") ? 44 : 24;

      if (!inText && !element.matches(".skip") && (height < smallest || width < smallest)) {
        problems.push(`Target of ${width} by ${height}: ${name(element)}`);
      }
    }

    return problems;
  });
}
