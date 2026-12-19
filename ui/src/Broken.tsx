import { Component, type ReactNode } from "react";

/** A page that can't be drawn shows this instead of an empty window. The bar
    above it keeps working, so the learner can go somewhere else. */
export default class Broken extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="empty" role="alert">
        <h2>This page can't be shown</h2>
        <p>Something in it can't be read. Your library is unchanged. Go back, or open another page from the bar above.</p>
      </div>
    );
  }
}
