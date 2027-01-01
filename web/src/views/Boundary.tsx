import { Callout } from "@vitavision/ui";
import { Component, type ReactNode } from "react";

interface Props {
  /** With another object here, the content gets a new chance. */
  of: readonly unknown[];
  children: ReactNode;
}

interface State {
  reason: string | null;
  of: readonly unknown[];
}

/** If its content cannot be drawn, the rest of the page stays, with the buttons that save the documents. */
export class Boundary extends Component<Props, State> {
  override state: State = { reason: null, of: this.props.of };

  static getDerivedStateFromError(error: unknown): Partial<State> {
    return { reason: error instanceof Error ? error.message : String(error) };
  }

  static getDerivedStateFromProps({ of }: Props, state: State): Partial<State> | null {
    return of.some((value, index) => value !== state.of[index]) ? { reason: null, of } : null;
  }

  override render() {
    if (this.state.reason === null) return this.props.children;
    return (
      <Callout className="m-4" tone="error" title="This part of the page cannot be drawn">
        {this.state.reason}. The documents are still there and can be saved.
      </Callout>
    );
  }
}
