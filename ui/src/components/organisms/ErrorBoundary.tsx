import { Component, type ReactNode } from 'react';
import { backend } from '../../backend';
import { errorLine } from '../../store/failure';

interface Props {
  children: ReactNode;
  /** What's drawn in place of the children once one has thrown. */
  fallback: (message: string) => ReactNode;
}

/** An error drawing the app (NFR-REL-03): logged (FR-HELP-04), and `fallback` drawn instead. */
export class ErrorBoundary extends Component<Props, { message: string | null }> {
  state = { message: null as string | null };

  static getDerivedStateFromError(e: unknown) {
    return { message: e instanceof Error ? e.message : String(e) };
  }

  componentDidCatch(e: unknown) {
    backend().platform.log(errorLine(e));
  }

  render() {
    return this.state.message === null ? this.props.children : this.props.fallback(this.state.message);
  }
}
