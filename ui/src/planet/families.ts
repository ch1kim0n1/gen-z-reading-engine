import type { PlanetFamily } from "../api";

/** How a family's land, sky and buildings look. A reading of the subject for the eye, not a fact about it. */
export type Style = {
  /** Shape of the land: how rough it is, and how its heights are cut. */
  land: { scale: number; height: number; cut: "smooth" | "ridges" | "terraces" | "facets"; sea: number };
  /** Land colors from the shore up to the peaks. */
  ground: [string, string, string, string];
  sea: string;
  deep: string;
  sky: string;
  /** Walls, trim and roofs. */
  wall: string;
  trim: string;
  roof: string;
  /** Windows, beacons and roads. */
  glow: string;
  /** Sides of the bases and towers. */
  sides: number;
  roofShape: "dome" | "gable" | "prism" | "flat";
  plant: "tree" | "crystal" | "mast" | "column" | "stone" | "palm";
  plantColor: string;
  /** Height of the town houses against their width. */
  tall: number;
};

export const FAMILIES: Record<PlanetFamily, Style> = {
  technological: {
    land: { scale: 1.7, height: 0.075, cut: "ridges", sea: -0.12 },
    ground: ["#1f3f5a", "#2c5877", "#41799a", "#a6daee"],
    sea: "#0d3f66", deep: "#071f38", sky: "#4fb7ff",
    wall: "#c9d6e2", trim: "#6d8296", roof: "#33475a", glow: "#5fe0ff",
    sides: 4, roofShape: "flat", plant: "mast", plantColor: "#7f98ad", tall: 3.4,
  },
  historical: {
    land: { scale: 1.35, height: 0.075, cut: "terraces", sea: -0.2 },
    ground: ["#d9b477", "#c79355", "#a96f3e", "#f0dcb4"],
    sea: "#2f7f86", deep: "#17505c", sky: "#f2b872",
    wall: "#efdcb6", trim: "#b98a4e", roof: "#a4502f", glow: "#ffcf7a",
    sides: 4, roofShape: "gable", plant: "column", plantColor: "#5f7a3c", tall: 1.1,
  },
  organic: {
    land: { scale: 1.5, height: 0.07, cut: "smooth", sea: 0.0 },
    ground: ["#c9bd7c", "#5c9a4a", "#2f6d3c", "#8f8a63"],
    sea: "#1f7fa8", deep: "#0e4a72", sky: "#8fe3d0",
    wall: "#f0ead8", trim: "#8a6a47", roof: "#5fae7a", glow: "#d6ff9a",
    sides: 20, roofShape: "dome", plant: "tree", plantColor: "#2c7a41", tall: 1.2,
  },
  mathematical: {
    land: { scale: 1.6, height: 0.085, cut: "facets", sea: -0.08 },
    ground: ["#8f8fc4", "#a9a7dc", "#cfd2f4", "#ffffff"],
    sea: "#3b3f8f", deep: "#22245c", sky: "#b3a4ff",
    wall: "#f1f0ff", trim: "#8d86d6", roof: "#6a5fd0", glow: "#c9b8ff",
    sides: 6, roofShape: "prism", plant: "crystal", plantColor: "#a99bff", tall: 2.2,
  },
  philosophical: {
    land: { scale: 1.15, height: 0.085, cut: "smooth", sea: -0.16 },
    ground: ["#a1829c", "#80689e", "#61528c", "#dcc4e0"],
    sea: "#4a4670", deep: "#2d2a4c", sky: "#c8a5d8",
    wall: "#e9e0e4", trim: "#a08a9c", roof: "#6e5a7c", glow: "#ffd9b0",
    sides: 8, roofShape: "dome", plant: "stone", plantColor: "#a598a8", tall: 1.0,
  },
  economic: {
    land: { scale: 1.45, height: 0.055, cut: "smooth", sea: 0.03 },
    ground: ["#d8c48e", "#7f9a6a", "#5d7a5c", "#a59f86"],
    sea: "#17456f", deep: "#0b2745", sky: "#7fb2e6",
    wall: "#e6e4da", trim: "#c69c45", roof: "#2c4a6b", glow: "#ffd773",
    sides: 4, roofShape: "flat", plant: "palm", plantColor: "#4a8650", tall: 3.8,
  },
  neutral: {
    land: { scale: 1.4, height: 0.07, cut: "smooth", sea: -0.05 },
    ground: ["#9aa0b4", "#7d86a3", "#626c8c", "#d4d9e8"],
    sea: "#2c4a86", deep: "#182c58", sky: "#93a9ff",
    wall: "#e6e9f4", trim: "#8c95b4", roof: "#4c5a8a", glow: "#ffe2a0",
    sides: 12, roofShape: "dome", plant: "tree", plantColor: "#5d7f86", tall: 1.6,
  },
};

/** Airless rock, before anything was read. A little of the family's own ground shows through. */
export const ROCK = ["#4b4a52", "#5d5b63", "#77747c", "#99959c"] as const;
