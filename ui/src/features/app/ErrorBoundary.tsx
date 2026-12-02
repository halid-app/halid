import { Component, type ReactNode } from 'react';
import { backend } from '../../backend';
import { errorLine } from '../../store/failure';

interface Props {
  children: ReactNode;
  /** The failure takes the window: the children draw its page, keys and all. */
  onError: (message: string) => void;
  /** When drawing that fails too. */
  fallback: (message: string) => ReactNode;
}

const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** An error drawing the app (NFR-REL-03): logged (FR-HELP-04), then the failure page, drawn once more. */
export class ErrorBoundary extends Component<Props, { message: string | null; handedOver: boolean }> {
  state = { message: null as string | null, handedOver: false };

  static getDerivedStateFromError(e: unknown) {
    return { message: messageOf(e) };
  }

  componentDidCatch(e: unknown) {
    backend().platform.log(errorLine(e));
    if (this.state.handedOver) return;
    this.props.onError(messageOf(e));
    this.setState({ message: null, handedOver: true });
  }

  render() {
    return this.state.message === null ? this.props.children : this.props.fallback(this.state.message);
  }
}
