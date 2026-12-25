import type { LandmarkKind, TerrainStage } from "../api";

/** What a landmark is called, what it holds, and what to do while it is empty. */
export const LANDMARK_INFO: Record<LandmarkKind, { name: string; holds: string; empty: string; action: string }> = {
  library: { name: "Knowledge Library", holds: "The lesson, its quotes and your questions", empty: "This concept has no lesson yet.", action: "Start the lesson" },
  observatory: { name: "Observatory", holds: "Diagrams, plots and other visuals in the lesson", empty: "This concept has no saved visuals yet. A lesson has them when the idea needs one.", action: "Open the lesson" },
  training: { name: "Training Center", holds: "Quizzes, cards, scenarios and checks", empty: "There is nothing to practice yet. The lesson brings the first quiz.", action: "Open the lesson" },
  theater: { name: "Story Theater", holds: "Storyboards, comic pages and pictures", empty: "This concept has no saved comic yet. Open its lesson to make one.", action: "Open the comic part" },
  broadcast: { name: "Broadcast Station", holds: "Saved narration and videos you added", empty: "This concept has no saved narration or video yet. The lesson can make or find one.", action: "Open the lesson" },
  archive: { name: "Personal Archive", holds: "Your notes and saved answers", empty: "You have no notes on this concept yet. Select text in its lesson to add one.", action: "Open the lesson" },
};

/** The look of a world. What the reader has shown is `MASTERY_LABEL`. */
export const STAGE_NAME: Record<TerrainStage, string> = {
  undiscovered: "Undiscovered world",
  explored: "Explored world",
  developing: "Developing world",
  mastered: "Mastered world",
};
