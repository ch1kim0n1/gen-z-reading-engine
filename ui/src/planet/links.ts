import type { PlanetConnection, PlanetRelation } from "../api";

/** What a relation is called and how its line is drawn. Never by color alone. */
export const RELATIONS: Record<PlanetRelation, { name: string; line: "solid" | "dashed" | "dotted" | "thin"; color: string; arrow?: boolean }> = {
  agrees: { name: "Agrees", line: "solid", color: "#7fd0e8" },
  disagrees: { name: "Disagrees", line: "dashed", color: "#ff9d6e" },
  builds_on: { name: "Builds on", line: "solid", color: "#a9c4ff", arrow: true },
  example_of: { name: "Example of", line: "dotted", color: "#c2e59a", arrow: true },
  shared_idea: { name: "Shared idea", line: "solid", color: "#f2cc7e" },
  ai: { name: "AI connection", line: "solid", color: "#dfe3f0" },
  keywords: { name: "Shared keywords", line: "thin", color: "#8c929e" },
};

/** The relation as a sentence, with the direction it was stored in. */
export function relationText(c: PlanetConnection): string {
  switch (c.relation) {
    case "agrees":
      return `Agrees with ${c.title}`;
    case "disagrees":
      return `Disagrees with ${c.title}`;
    case "builds_on":
      return c.outgoing ? `Builds on ${c.title}` : `${c.title} builds on this`;
    case "example_of":
      return c.outgoing ? `An example of ${c.title}` : `${c.title} is an example of this`;
    case "shared_idea":
      return `Shares an idea with ${c.title}`;
    case "ai":
      return `Connected to ${c.title}`;
    case "keywords":
      return `Shares key words with ${c.title}`;
  }
}

/** Worlds shown in orbit; the list has them all. */
export const IN_ORBIT = 5;
