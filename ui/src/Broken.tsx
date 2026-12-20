import { Component, type ReactNode } from "react";

/** A page or Settings section that can't be drawn shows this instead of an empty
    window. The bar or the list beside it keeps working. */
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
        <p>Something in it can't be read. Your library is unchanged. Open another page to go on.</p>
      </div>
    );
  }
}
