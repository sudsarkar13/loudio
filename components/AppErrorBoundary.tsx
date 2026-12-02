"use client";

import { Component, type ErrorInfo, type ReactNode } from "react";

import { describeError, logDiagnostic } from "@/lib/diagnostics";

interface State {
	error: Error | null;
}

let isListening = false;

/** Errors outside React's render, such as a failed promise, go to the log too. */
function listenForUncaughtErrors(): void {
	if (isListening || typeof window === "undefined") return;
	isListening = true;
	window.addEventListener("error", (event) => {
		logDiagnostic("error", "ui", "Uncaught error", {
			...describeError(event.error ?? event.message),
			source: `${event.filename}:${event.lineno}:${event.colno}`,
		});
	});
	window.addEventListener("unhandledrejection", (event) => {
		logDiagnostic("error", "ui", "Unhandled promise rejection", describeError(event.reason));
	});
}

/**
 * Keeps a failure in one part of the page from leaving a blank window: the
 * error is logged, and the reader gets a way to reload.
 */
export class AppErrorBoundary extends Component<{ children: ReactNode }, State> {
	state: State = { error: null };

	static getDerivedStateFromError(error: Error): State {
		return { error };
	}

	componentDidMount(): void {
		listenForUncaughtErrors();
	}

	componentDidCatch(error: Error, info: ErrorInfo): void {
		logDiagnostic("error", "ui", "The page failed to render", {
			...describeError(error),
			stack: error.stack ?? "",
			componentStack: info.componentStack ?? "",
		});
	}

	render(): ReactNode {
		if (!this.state.error) return this.props.children;
		return (
			<div className="app-crash" role="alert">
				<h1>Something went wrong</h1>
				<p>Loudio hit an error it could not recover from. It has been written to the diagnostic log.</p>
				<pre>{this.state.error.message}</pre>
				<button type="button" className="btn btn-primary" onClick={() => window.location.reload()}>
					Reload
				</button>
			</div>
		);
	}
}
